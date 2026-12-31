//! Signing in: who is meant, how often it may be tried, and what follows.

use std::net::IpAddr;

use laravel::model::{create, update};
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use laravel::{db, lang, mail};

use crate::domain::notifications::{self, About, Kind};
use crate::domain::passwords::Secret;
use crate::domain::passwords::hashing::{self, Keep};
use crate::domain::registration::normalize_email;
use crate::domain::{handles, profiles};
use crate::mail::new_device::NewDeviceEmail;
use crate::models::{LoginDevice, SecurityNotice, User};

/// Attempts on one account within `WINDOW_MINUTES`: one count for each browser the owner has
/// signed in from, and one shared by everyone else.
pub const ACCOUNT_LIMIT: u32 = 10;
/// Attempts from one network, on any accounts, within `WINDOW_MINUTES`.
pub const SOURCE_LIMIT: u32 = 50;
/// Attempts from one network on one account within a minute.
const BURST_LIMIT: u32 = 5;
const WINDOW_MINUTES: i32 = 15;

pub const DEVICE_COOKIE: &str = "device";
const DEVICE_LENGTH: usize = 40;

/// Where emailed confirmation links lead.
const VERIFICATION_LINKS: [&str; 2] = ["/email/verify/", "/verify-email/"];

/// Pages that make no sense right after signing in.
const GUEST_PAGES: [&str; 6] = [
    "/login",
    "/logout",
    "/register",
    "/forgot-password",
    "/reset-password",
    "/two-factor-challenge",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Identifier<'a> {
    Email(&'a str),
    Handle(&'a str),
}

/// An address has an `@` inside; a handle has none, though it may be typed as `@name`.
pub fn identify(input: &str) -> Identifier<'_> {
    let bare = input.strip_prefix('@').unwrap_or(input);
    if bare.contains('@') {
        Identifier::Email(input)
    } else {
        Identifier::Handle(bare)
    }
}

async fn find(identifier: &Identifier<'_>) -> laravel::Result<Option<User>> {
    match *identifier {
        Identifier::Email(email) => User::first_where(User::email.eq(email)).await,
        Identifier::Handle(handle) => match handles::find_current(handle).await? {
            Some(profile) => User::find(profile.user_id).await,
            None => Ok(None),
        },
    }
}

#[derive(Debug)]
pub enum Refusal {
    Credentials,
    Throttled { seconds: u64 },
    Frozen { until: Timestamp },
}

impl Refusal {
    pub fn message(&self) -> String {
        match self {
            Self::Credentials => lang::get!("These credentials do not match our records."),
            Self::Throttled { seconds } => lang::get!("auth.throttled", seconds = seconds),
            Self::Frozen { until } => frozen_message(*until),
        }
    }
}

pub fn frozen_message(until: Timestamp) -> String {
    lang::get!("auth.frozen", until = until.strftime("%Y-%m-%d %H:%M UTC"))
}

/// The network a request comes from: an IPv4 address or an IPv6 `/64`.
fn network(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.to_string(),
        IpAddr::V6(ip) => {
            let [a, b, c, d, ..] = ip.segments();
            format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
        }
    }
}

/// Counts one attempt, or says how long to wait.
async fn count(key: &str, max: u32) -> laravel::Result<Option<u64>> {
    let limit = Limit::per(max, WINDOW_MINUTES.minutes());

    Ok(rate_limit::attempt(key, limit)
        .await?
        .err()
        .map(|refused| refused.retry_after().as_secs().max(1)))
}

/// What one attempt on an account is counted against. A browser that has signed in to it before
/// has an allowance of its own, so strangers cannot use up the owner's.
async fn account_key(account: Option<&User>, name: &str, device: Option<&str>) -> laravel::Result<String> {
    let Some(user) = account else {
        return Ok(format!("login-unknown:{name}"));
    };
    if let Some(device) = device
        && is_known(user, device).await?
    {
        return Ok(format!("login-device:{}:{device}", user.id));
    }

    Ok(format!("login-account:{}", user.id))
}

/// Checks the credentials without signing anyone in. A freeze is only mentioned to someone who
/// knows the password. `device` is what the browser's device cookie holds.
///
/// Where no second factor follows, an outdated hash is renewed here: everything that could refuse
/// the sign-in has passed by then. With a second factor it waits until the owner is in.
pub async fn check(
    input: &str,
    password: &Secret,
    source: IpAddr,
    device: Option<&str>,
) -> laravel::Result<Result<User, Refusal>> {
    if let Some(seconds) = count(&format!("login-source:{}", network(source)), SOURCE_LIMIT).await? {
        return Ok(Err(Refusal::Throttled { seconds }));
    }

    // Handles ignore case; in an address only the domain does.
    let name = match identify(input) {
        Identifier::Email(email) => normalize_email(email),
        Identifier::Handle(handle) => handle.to_lowercase(),
    };
    let account = find(&identify(&name)).await?;
    // Email and handle of one account share the counter; unknown names are counted alike.
    let key = account_key(account.as_ref(), &name, device).await?;
    if let Some(seconds) = count(&key, ACCOUNT_LIMIT).await? {
        return Ok(Err(Refusal::Throttled { seconds }));
    }

    let who = account.as_ref().map_or(name.clone(), |user| user.id.to_string());
    let burst = format!("login-minute:{who}|{}", network(source));
    let limit = Limit::per_minute(BURST_LIMIT);
    if let Err(refused) = rate_limit::attempt(&burst, limit).await? {
        let seconds = refused.retry_after().as_secs().max(1);
        return Ok(Err(Refusal::Throttled { seconds }));
    }

    // An unknown name is still checked, so that it takes as long as a wrong password.
    let matches = hashing::verify(password, account.as_ref().map(|user| &user.password)).await?;
    let Some(user) = account.filter(|_| matches) else {
        return Ok(Err(Refusal::Credentials));
    };
    rate_limit::clear(&key).await?;
    rate_limit::clear(&burst).await?;
    if let Some(until) = user.frozen() {
        return Ok(Err(Refusal::Frozen { until }));
    }

    // The account is read again: a reset that finished while the password was being checked
    // must not be let in with the old one.
    let renewed = if user.two_factor.is_some() {
        User::find(user.id)
            .await?
            .filter(|fresh| fresh.password == user.password)
    } else {
        let keep = Keep { session: None, device };
        hashing::renew(user, password, keep).await?
    };

    Ok(match renewed {
        None => Err(Refusal::Credentials),
        Some(user) => match user.frozen() {
            Some(until) => Err(Refusal::Frozen { until }),
            None => Ok(user),
        },
    })
}

pub async fn record_sign_in(user: &User) -> laravel::Result<()> {
    let mut user = user.clone();
    update!(user {
        last_login_at: Some(laravel::now().timestamp())
    })
    .await
}

fn device_id(known: Option<String>) -> String {
    known
        .filter(|id| id.len() == DEVICE_LENGTH && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or_else(|| laravel::str::random(DEVICE_LENGTH))
}

async fn is_known(user: &User, device: &str) -> laravel::Result<bool> {
    LoginDevice::query()
        .filter(LoginDevice::user_id.eq(user.id))
        .filter(LoginDevice::device.eq(device))
        .exists()
        .await
}

/// Notes that a known browser signed in again, so that it is not forgotten while in use.
async fn touch(user: &User, device: &str, user_agent: Option<&str>) -> laravel::Result<()> {
    let user_agent = user_agent.map(|agent| agent.chars().take(200).collect::<String>());
    update!(
        LoginDevice::query()
            .filter(LoginDevice::user_id.eq(user.id))
            .filter(LoginDevice::device.eq(device)) {
            user_agent: user_agent,
        }
    )
    .await?;

    Ok(())
}

/// `touch` for a sign-in by remember cookie, which shows no form.
pub async fn seen_again(user: &User, device: Option<String>, user_agent: Option<&str>) -> laravel::Result<()> {
    match device {
        Some(device) => touch(user, &device, user_agent).await,
        None => Ok(()),
    }
}

async fn store_device(user: &User, device: &str, user_agent: Option<&str>, report: bool) -> laravel::Result<()> {
    let user_agent = user_agent.map(|agent| agent.chars().take(200).collect::<String>());
    let stored = db::transaction(async |_| {
        create!(LoginDevice {
            user_id: user.id,
            device: device,
            user_agent: user_agent.clone(),
        })
        .await?;
        if report {
            let notice = create!(SecurityNotice {
                user_id: user.id,
                kind: "new_device",
                user_agent: user_agent.clone(),
            })
            .await?;
            let key = format!("notice:{}", notice.id);
            notifications::security(user.id, Kind::NewDevice, key, About::Notice(notice.id)).await?;
            mail::to(user)
                .queue(NewDeviceEmail::new(laravel::now().timestamp(), user_agent.as_deref()))
                .await?;
        }

        Ok(())
    })
    .await;

    match stored {
        // A simultaneous sign-in from the same browser got there first.
        Err(error) if !db::is_unique_violation(&error) => Err(error),
        _ => Ok(()),
    }
}

/// Remembers the browser, and tells the owner when an account that already has one is used from
/// another. Returns the value the browser has to keep.
pub async fn record_device(user: &User, known: Option<String>, user_agent: Option<&str>) -> laravel::Result<String> {
    let device = device_id(known);
    if is_known(user, &device).await? {
        touch(user, &device, user_agent).await?;
    } else {
        // The first browser of an account has nothing to differ from.
        let report = LoginDevice::query()
            .filter(LoginDevice::user_id.eq(user.id))
            .exists()
            .await?;
        store_device(user, &device, user_agent, report).await?;
    }

    Ok(device)
}

/// Remembers a browser whose owner is being told about it in another way.
pub async fn trust_device(user: &User, known: Option<String>, user_agent: Option<&str>) -> laravel::Result<String> {
    let device = device_id(known);
    if !is_known(user, &device).await? {
        store_device(user, &device, user_agent, false).await?;
    }

    Ok(device)
}

/// The path of `url` if it points into this application, never at another site.
pub fn internal_path(url: &str, origin: &str) -> Option<String> {
    let path = if url.starts_with('/') {
        url
    } else {
        url.strip_prefix(origin)?
    };
    let internal =
        path.starts_with('/') && !path.starts_with("//") && !path.contains('\\') && !path.chars().any(char::is_control);
    let page = path.split(['?', '#']).next().unwrap_or_default();
    let guest_page = GUEST_PAGES
        .iter()
        .any(|guest| page == *guest || page.strip_prefix(guest).is_some_and(|rest| rest.starts_with('/')));

    (internal && !guest_page).then(|| path.to_owned())
}

/// What a signed-in account still has to do before it is let in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfinished {
    Email,
    Questionnaire,
}

pub async fn unfinished(user: &User) -> laravel::Result<Option<Unfinished>> {
    Ok(if user.email_verified_at.is_none() {
        Some(Unfinished::Email)
    } else if profiles::find(user.id).await?.is_none() {
        Some(Unfinished::Questionnaire)
    } else {
        None
    })
}

/// Whether the path is one of the emailed links that complete the first step.
pub fn is_verification_link(path: &str) -> bool {
    VERIFICATION_LINKS.iter().any(|prefix| path.starts_with(prefix))
}
