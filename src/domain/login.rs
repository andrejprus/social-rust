//! Signing in: who is meant, how often it may be tried, and what follows.

pub mod admission;
pub mod completion;
pub mod flow;

use std::net::IpAddr;

use laravel::model::{create, update};
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use laravel::{db, lang, mail};
use laravel_cache::rate_limit::{Bucket, TooManyAttempts};

use crate::config::security::SecurityConfig;
use crate::domain::notifications::{self, About, Kind};
use crate::domain::passwords::Secret;
use crate::domain::passwords::hashing;
use crate::domain::registration::normalize_email;
use crate::domain::{handles, profiles};
use crate::mail::new_device::NewDeviceEmail;
use crate::models::{LoginDevice, SecurityNotice, User};

/// Attempts within `WINDOW_MINUTES`, both on one typed name from one network, which is said out
/// loud, and on one account, which is not: one count there for each browser the owner has signed
/// in from, and one shared by everyone else.
pub const ACCOUNT_LIMIT: u32 = 10;
/// Attempts from one network, on any accounts, within `WINDOW_MINUTES`.
pub const SOURCE_LIMIT: u32 = 50;
/// Attempts on one typed name from one network within a minute.
const BURST_LIMIT: u32 = 5;
const WINDOW_MINUTES: i32 = 15;

/// How long a browser that asked to be remembered can stay signed in.
pub const REMEMBER_DAYS: u32 = 30;

/// The same, or the longest a session may last where that is shorter, in whole days.
pub fn remember_days() -> u64 {
    let hours = laravel::config().section::<SecurityConfig>().session_absolute_hours;

    (u64::from(REMEMBER_DAYS) * 24)
        .min(u64::try_from(hours).unwrap_or(u64::MAX))
        .div_ceil(24)
        .max(1)
}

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

/// What was typed to sign in, as the one key it is looked up by. The key of one kind is never
/// tried as the other.
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoginIdentifier {
    /// The form of an address that the database keeps to one account.
    Email(String),
    Handle(String),
}

impl LoginIdentifier {
    /// Judges the shape alone, more widely than sign-up does, so that no address or handle
    /// given out earlier is locked out. `None` for what can be neither.
    pub fn parse(typed: &str) -> Option<Self> {
        if typed.contains(['\0', '\r', '\n']) {
            return None;
        }
        let typed = typed.trim();
        match identify(typed) {
            Identifier::Email(address) => {
                let (local, domain) = address.rsplit_once('@')?;
                let whole = !local.is_empty() && !domain.is_empty() && !address.chars().any(char::is_whitespace);

                whole.then(|| Self::Email(normalize_email(address)))
            }
            Identifier::Handle(handle) => {
                let whole = !handle.is_empty() && !handle.chars().any(|c| c.is_whitespace() || c.is_control());

                whole.then(|| Self::Handle(handle.to_ascii_lowercase()))
            }
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Email(_) => "email",
            Self::Handle(_) => "handle",
        }
    }

    /// The key alone, whichever kind it is.
    pub fn key(&self) -> &str {
        match self {
            Self::Email(key) | Self::Handle(key) => key,
        }
    }

    async fn find(&self) -> laravel::Result<Option<User>> {
        match self {
            Self::Email(key) => User::first_where(User::email_key.eq(key)).await,
            Self::Handle(key) => match handles::find_current(key).await? {
                Some(profile) => User::find(profile.user_id).await,
                None => Ok(None),
            },
        }
    }
}

#[derive(Debug)]
pub enum Refusal {
    /// Wrong pair, closed account or too many tries on the account: told apart only in the log.
    Credentials,
    Throttled {
        seconds: u64,
    },
}

/// What the log may say of a refusal: a reason from a closed list, never what was typed.
fn refused(reason: &'static str) -> Refusal {
    tracing::info!(reason, "a sign-in was refused");

    Refusal::Credentials
}

pub fn throttled_message(seconds: u64) -> String {
    lang::choice!(seconds, "auth.throttled", "auth.throttled", seconds = seconds)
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

/// The seconds a refused attempt has to wait, never fewer than it really is.
pub fn wait(refused: &TooManyAttempts) -> u64 {
    u64::try_from(refused.retry_after().as_millis().div_ceil(1000))
        .unwrap_or(u64::MAX)
        .max(1)
}

/// Gives back what an attempt took that was never decided, because something of ours failed.
async fn give_back(taken: &[Bucket]) {
    for bucket in taken {
        // The failure that brought us here is the one to report.
        let _ = bucket.give_back().await;
    }
}

/// Checks the credentials without signing anyone in. A frozen account is refused like a wrong
/// password: its own words would confirm the password. `device` is what the browser's device
/// cookie holds.
///
/// A visible pause follows only from what was typed and where it came from. The limit on an
/// account answers like a wrong password, after the same work: said out loud, it would show that
/// an address and a handle belong together. The one on the network stays counted whatever
/// happens; the others are given back when the check itself fails.
pub async fn check(
    identifier: &LoginIdentifier,
    password: &Secret,
    source: IpAddr,
    device: Option<&str>,
) -> laravel::Result<Result<User, Refusal>> {
    let window = |max| Limit::per(max, WINDOW_MINUTES.minutes());
    let source = network(source);
    if let Err(refused) = rate_limit::attempt(&format!("login-source:{source}"), window(SOURCE_LIMIT)).await? {
        return Ok(Err(Refusal::Throttled {
            seconds: wait(&refused),
        }));
    }

    let name = identifier.key().to_owned();
    let account = identifier.find().await?;
    // A browser that has signed in to the account before counts apart, so that strangers cannot
    // use up the owner's allowance.
    let known = match (&account, device) {
        (Some(user), Some(device)) if is_known(user, device).await? => Some(device),
        _ => None,
    };
    let who = known.map_or_else(|| name.clone(), |device| format!("{name}|{device}"));
    let burst = format!("login-minute:{who}|{source}");
    let typed = format!("login-input:{who}|{source}");
    let account_key = account.as_ref().map(|user| match known {
        Some(device) => format!("login-device:{}:{device}", user.id),
        None => format!("login-account:{}", user.id),
    });

    let mut taken = Vec::new();
    for (key, limit) in [
        (&burst, Limit::per_minute(BURST_LIMIT)),
        (&typed, window(ACCOUNT_LIMIT)),
    ] {
        match Bucket::new(key, limit).attempt().await? {
            Ok((_, bucket)) => taken.push(bucket),
            Err(refused) => {
                return Ok(Err(Refusal::Throttled {
                    seconds: wait(&refused),
                }));
            }
        }
    }
    let mut open = true;
    if let Some(key) = &account_key {
        match Bucket::new(key, window(ACCOUNT_LIMIT)).attempt().await? {
            Ok((_, bucket)) => taken.push(bucket),
            Err(_) => open = false,
        }
    }

    // An unknown name and a closed account are still checked, so that they take as long as a
    // wrong password.
    let matches = match hashing::verify(password, account.as_ref().map(|user| &user.password)).await {
        Ok(matches) => matches,
        Err(error) => {
            give_back(&taken).await;
            return Err(error);
        }
    };
    let Some(user) = account.filter(|_| matches && open) else {
        return Ok(Err(refused(if open { "no_match" } else { "account_limit" })));
    };
    // Before anything is cleared: a limit that lifted for the right password only would say
    // which one it is.
    if admission::admit(&user).is_err() {
        return Ok(Err(refused("frozen")));
    }
    for key in [Some(&burst), Some(&typed), account_key.as_ref()].into_iter().flatten() {
        rate_limit::clear(key).await?;
    }

    // The account is read again: a reset that finished while the password was being checked
    // must not be let in with the old one. A new hash may be the same password written again,
    // so it is asked before refusing.
    let fresh = match User::find(user.id).await? {
        Some(fresh) if fresh.password == user.password => Some(fresh),
        Some(fresh) if hashing::verify(password, Some(&fresh.password)).await? => Some(fresh),
        _ => None,
    };

    Ok(match fresh {
        None => Err(refused("changed_meanwhile")),
        Some(user) if admission::admit(&user).is_err() => Err(refused("frozen")),
        Some(user) => Ok(user),
    })
}

/// The last sign-in of an account, which never goes back.
pub async fn record_sign_in(user: &User) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    update!(
        User::query().filter(
            User::id.eq(user.id) & (User::last_login_at.is_null() | User::last_login_at.lt(Some(now)))
        ) {
            last_login_at: Some(now),
        }
    )
    .await?;

    Ok(())
}

fn device_id(known: Option<String>) -> String {
    known
        .filter(|id| id.len() == DEVICE_LENGTH && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or_else(|| laravel::str::random(DEVICE_LENGTH))
}

async fn known_device(user: &User, device: &str) -> laravel::Result<Option<LoginDevice>> {
    LoginDevice::query()
        .filter(LoginDevice::user_id.eq(user.id))
        .filter(LoginDevice::device.eq(device))
        .first()
        .await
}

async fn is_known(user: &User, device: &str) -> laravel::Result<bool> {
    Ok(known_device(user, device).await?.is_some())
}

/// Notes that a known browser signed in again, so that it is not forgotten while in use.
async fn touch(user: &User, device: &str, user_agent: Option<&str>) -> laravel::Result<()> {
    let user_agent = shortened(user_agent);
    update!(
        LoginDevice::query()
            .filter(LoginDevice::user_id.eq(user.id))
            .filter(LoginDevice::device.eq(device)) {
            user_agent: user_agent,
            last_seen_at: Some(laravel::now().timestamp()),
        }
    )
    .await?;

    Ok(())
}

fn shortened(user_agent: Option<&str>) -> Option<String> {
    user_agent.map(|agent| agent.chars().take(200).collect())
}

/// `touch` for a sign-in by remember cookie, which shows no form.
pub async fn seen_again(user: &User, device: Option<String>, user_agent: Option<&str>) -> laravel::Result<()> {
    match device {
        Some(device) => touch(user, &device, user_agent).await,
        None => Ok(()),
    }
}

/// Stores a browser new to the account, with the notice where one is owed. Runs within the
/// caller's transaction. `event` is the sign-in that brought it, where one did.
async fn store_device(
    user: &User,
    device: &str,
    user_agent: Option<&str>,
    report: bool,
    event: Option<u64>,
) -> laravel::Result<u64> {
    let user_agent = shortened(user_agent);
    let row = create!(LoginDevice {
        user_id: user.id,
        device: device,
        user_agent: user_agent.clone(),
        first_login_event_id: event,
        last_seen_at: Some(laravel::now().timestamp()),
    })
    .await?;
    if report {
        let notice = create!(SecurityNotice {
            user_id: user.id,
            kind: "new_device",
            user_agent: user_agent,
        })
        .await?;
        let key = format!("notice:{}", notice.id);
        notifications::security(user.id, Kind::NewDevice, key, About::Notice(notice.id)).await?;
    }

    Ok(row.id)
}

/// The browser of a sign-in being completed: its row, and whether the owner is to be mailed about
/// it. `user` is as read before this sign-in.
async fn note_device(user: &User, device: &str, user_agent: Option<&str>, event: u64) -> laravel::Result<(u64, bool)> {
    if let Some(row) = known_device(user, device).await? {
        touch(user, device, user_agent).await?;
        return Ok((row.id, false));
    }
    // The first sign-in of an account has nothing to differ from.
    let report = user.last_login_at.is_some()
        || LoginDevice::query()
            .filter(LoginDevice::user_id.eq(user.id))
            .exists()
            .await?;
    let row = store_device(user, device, user_agent, report, Some(event)).await?;

    // What a sign-in looked like goes to no address nobody has shown to be theirs.
    Ok((row, report && user.email_verified_at.is_some()))
}

async fn mail_new_device(user: &User, user_agent: Option<&str>) -> laravel::Result<()> {
    mail::to(user)
        .queue(NewDeviceEmail::new(
            laravel::now().timestamp(),
            shortened(user_agent).as_deref(),
        ))
        .await?;

    Ok(())
}

/// Remembers a browser whose owner is being told about it in another way.
pub async fn trust_device(user: &User, known: Option<String>, user_agent: Option<&str>) -> laravel::Result<String> {
    let device = device_id(known);
    if !is_known(user, &device).await? {
        let stored = db::transaction(async |_| store_device(user, &device, user_agent, false, None).await).await;
        match stored {
            // A simultaneous sign-in from the same browser got there first.
            Err(error) if !db::is_unique_violation(&error) => return Err(error),
            _ => {}
        }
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
/// Whether `path` is the signed link of a letter itself, which is never kept to return to.
pub fn is_entry_link(path: &str) -> bool {
    path.strip_prefix("/email/verify/")
        .is_some_and(|rest| rest.contains('/'))
}

pub fn is_verification_link(path: &str) -> bool {
    VERIFICATION_LINKS.iter().any(|prefix| path.starts_with(prefix))
}
