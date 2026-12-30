//! Signing in: who is meant, how often it may be tried, and what follows.

use std::net::IpAddr;

use laravel::auth::Auth;
use laravel::cookie::Cookie;
use laravel::hash::Password;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use laravel::{db, lang, mail};

use crate::domain::notifications::{self, About, Kind};
use crate::domain::registration::normalize_email;
use crate::domain::{handles, profiles};
use crate::http::handlers::verification;
use crate::mail::new_device::NewDeviceEmail;
use crate::models::{LoginDevice, SecurityNotice, User};

/// Attempts on one account within `WINDOW_MINUTES`: one count for each browser the owner has
/// signed in from, and one shared by everyone else.
pub const ACCOUNT_LIMIT: u32 = 10;
/// Attempts from one network, on any accounts, within `WINDOW_MINUTES`.
pub const SOURCE_LIMIT: u32 = 50;
const WINDOW_MINUTES: i32 = 15;

pub const DEVICE_COOKIE: &str = "device";
const DEVICE_LENGTH: usize = 40;

/// Where `Authenticate` keeps the page a guest asked for.
const INTENDED: &str = "url.intended";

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
pub async fn check(
    auth: &Auth<User>,
    input: &str,
    password: &Password,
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

    // An unknown name is still checked, so that it takes as long as a wrong password.
    let login = account.as_ref().map_or(name.as_str(), |user| user.email.as_str());
    let Some(user) = auth.validate(login, password).await? else {
        return Ok(Err(Refusal::Credentials));
    };
    rate_limit::clear(&key).await?;

    Ok(match user.frozen_until.filter(|_| user.is_frozen()) {
        Some(until) => Err(Refusal::Frozen { until }),
        None => Ok(user),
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

pub fn device_cookie(device: String) -> Cookie {
    Cookie::new(DEVICE_COOKIE, device).forever()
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

/// Where to go after signing in: the first unfinished step, else the page asked for, else the feed.
pub async fn destination(user: &User, request: &Request) -> laravel::Result<Redirect> {
    let session = request.session()?;
    let intended = session
        .pull::<String>(INTENDED)
        .and_then(|url| internal_path(&url, &request.origin()));

    let step = if user.email_verified_at.is_none() {
        // The link that completes the step is what they came for.
        let is_link = |path: &&str| VERIFICATION_LINKS.iter().any(|prefix| path.starts_with(prefix));
        if let Some(link) = intended.as_deref().filter(is_link) {
            return Ok(Redirect::to(link));
        }
        Some(redirect!(verification::notice))
    } else if profiles::find(user.id).await?.is_none() {
        Some(Redirect::to("/onboarding"))
    } else {
        None
    };

    Ok(match (step, intended) {
        (Some(step), intended) => {
            if let Some(path) = intended {
                session.put(INTENDED, path);
            }
            step
        }
        (None, Some(path)) => Redirect::to(path),
        (None, None) => Redirect::to("/feed"),
    })
}

/// Everything that follows a completed sign-in, with or without a second factor.
pub async fn complete(user: &User, request: &Request) -> laravel::Result<Redirect> {
    record_sign_in(user).await?;
    let device = record_device(user, request.cookie(DEVICE_COOKIE), request.header("user-agent")).await?;

    Ok(destination(user, request).await?.with_cookie(device_cookie(device)))
}
