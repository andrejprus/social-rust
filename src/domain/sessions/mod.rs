//! The sign-ins of an account: one row for each browser session, what ended it and why. The
//! framework keeps the session itself; the row is what lets one be seen, ended and refused.

pub mod agent;
pub mod list;

use std::net::IpAddr;

use laravel::db::{self, Condition};
use laravel::model::{create, update};
use laravel::session::Session;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use crate::config::security::SecurityConfig;
use crate::domain::login::admission::Scope;
use crate::models::{DeviceSession, LoginDevice, User};

/// Where the session keeps the public id of its row.
pub const KEY: &str = "device_session";
/// Marks a sign-in by password or code from before the guard lets it in until its row is stored.
pub const UNFINISHED: &str = "unfinished_sign_in";
const ID_LENGTH: usize = 32;
/// Use is noted at most this often.
const TOUCH_SECONDS: i64 = 60;

/// Why a session is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Logout,
    /// Ended from another of the owner's sessions.
    Remote,
    /// Ended together with every other one.
    Others,
    PasswordChanged,
    PasswordReset,
    TwoFactorChanged,
    /// The password was written in a newer form, which signs other browsers out.
    StorageUpdated,
    EmailChanged,
    Disputed,
    Frozen,
    /// Given up for a newer sign-in.
    Replaced,
    ExpiredIdle,
    ExpiredAbsolute,
}

impl Reason {
    /// How it is stored, and the key of `session.reason.*`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Logout => "logout",
            Self::Remote => "remote",
            Self::Others => "others",
            Self::PasswordChanged => "password_changed",
            Self::PasswordReset => "password_reset",
            Self::TwoFactorChanged => "two_factor_changed",
            Self::StorageUpdated => "storage_updated",
            Self::EmailChanged => "email_changed",
            Self::Disputed => "disputed",
            Self::Frozen => "frozen",
            Self::Replaced => "replaced",
            Self::ExpiredIdle => "expired_idle",
            Self::ExpiredAbsolute => "expired_absolute",
        }
    }
}

/// The browser a request comes from.
pub struct Origin<'a> {
    /// What the device cookie holds; empty without one.
    pub device: &'a str,
    pub user_agent: &'a str,
    pub ip: IpAddr,
    /// Whether it holds a remember cookie.
    pub remembered: bool,
}

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// The newest use after which a session has been idle too long.
pub fn idle_since() -> Timestamp {
    let seconds = i64::try_from(laravel::config().session.lifetime.as_secs()).unwrap_or(i64::MAX);
    now() - seconds.seconds()
}

fn absolute_from(signed_in: Timestamp) -> Timestamp {
    let hours = laravel::config().section::<SecurityConfig>().session_absolute_hours;
    signed_in + hours.max(1).hours()
}

/// Sessions that still sign somebody in. A remembered browser comes back after being idle, so it
/// stays open, and can be ended, until the absolute limit.
pub fn open() -> Condition {
    DeviceSession::revoked_at.is_null()
        & DeviceSession::expires_at.gt(now())
        & (DeviceSession::remembered.eq(true) | DeviceSession::last_active_at.gt(idle_since()))
}

pub fn current_id(session: &Session) -> Option<String> {
    session.get::<String>(KEY)
}

/// Whether the account has as many sessions as it may, so that a further one has to wait.
async fn is_full(user: u64) -> laravel::Result<bool> {
    let max = laravel::config().section::<SecurityConfig>().max_sessions;
    if max == 0 {
        return Ok(false);
    }
    let held = DeviceSession::query()
        .filter(DeviceSession::user_id.eq(user))
        .filter(DeviceSession::pending.eq(false))
        .filter(open())
        .count()
        .await?;

    Ok(held >= max)
}

async fn create_row(
    user: &User,
    origin: &Origin<'_>,
    expires_at: Timestamp,
    pending: bool,
) -> laravel::Result<DeviceSession> {
    create!(DeviceSession {
        public_id: laravel::str::random(ID_LENGTH),
        user_id: user.id,
        security_version: user.security_version,
        device: origin.device,
        browser: agent::browser(origin.user_agent),
        os: agent::os(origin.user_agent),
        region: None::<String>,
        ip_masked: agent::mask(origin.ip),
        remembered: origin.remembered,
        pending: pending,
        last_active_at: now(),
        expires_at: expires_at,
    })
    .await
}

async fn known(user: u64, device: &str) -> laravel::Result<Option<LoginDevice>> {
    LoginDevice::query()
        .filter(LoginDevice::user_id.eq(user))
        .filter(LoginDevice::device.eq(device))
        .first()
        .await
}

/// A row for a sign-in by password. One browser has one session, so what it had before ends.
/// Only a sign-in that asks to be remembered lets this browser stay signed in; any other takes
/// that back.
pub async fn start(
    account: &User,
    origin: &Origin<'_>,
    remember: bool,
    event: u64,
    scope: &str,
) -> laravel::Result<String> {
    db::transaction(async |_| {
        let user = account.id;
        let signed_in = now();
        update!(
            LoginDevice::query()
                .filter(LoginDevice::user_id.eq(user))
                .filter(LoginDevice::device.eq(origin.device)) {
                signed_in_at: Some(signed_in),
                remember_revoked_at: (!remember).then_some(signed_in),
            }
        )
        .await?;
        update!(
            DeviceSession::query()
                .filter(DeviceSession::user_id.eq(user))
                .filter(DeviceSession::device.eq(origin.device))
                .filter(DeviceSession::revoked_at.is_null()) {
                revoked_at: Some(signed_in),
                revoked_reason: Some(Reason::Replaced.as_str().to_owned()),
            }
        )
        .await?;

        let pending = is_full(user).await?;

        let mut row = create_row(account, origin, absolute_from(signed_in), pending).await?;
        update!(row {
            login_event_id: Some(event),
            scope: Some(scope.to_owned()),
        })
        .await?;

        Ok(row.public_id)
    })
    .await
}

/// The address was confirmed from this session: the same sign-in now reaches everything.
pub async fn promote(user: u64, session: &Session) -> laravel::Result<()> {
    if let Some(id) = current_id(session) {
        update!(
            DeviceSession::query()
                .filter(DeviceSession::user_id.eq(user))
                .filter(DeviceSession::public_id.eq(id)) {
                scope: Some(Scope::Member.as_str().to_owned()),
            }
        )
        .await?;
    }

    Ok(())
}

/// The row for a session that a remember cookie made. `None` where the browser may not come
/// back in without a password.
///
/// Requests sent together each restore a session of their own and only one cookie survives, so
/// they share the row instead of replacing each other's.
pub async fn resume(account: &User, origin: &Origin<'_>) -> laravel::Result<Option<String>> {
    db::transaction(async |_| {
        let user = account.id;
        let Some(mut device) = known(user, origin.device).await? else {
            return Ok(None);
        };
        if device.remember_revoked_at.is_some() {
            return Ok(None);
        }
        if let Some(row) = DeviceSession::query()
            .filter(DeviceSession::user_id.eq(user))
            .filter(DeviceSession::device.eq(origin.device))
            .filter(open())
            .latest(DeviceSession::id)
            .first()
            .await?
        {
            return Ok(Some(row.public_id));
        }
        let signed_in = match device.signed_in_at {
            Some(at) => at,
            None => {
                let at = now();
                update!(device { signed_in_at: Some(at) }).await?;
                at
            }
        };
        let expires_at = absolute_from(signed_in);
        if expires_at <= now() {
            return Ok(None);
        }

        let pending = is_full(user).await?;

        Ok(Some(create_row(account, origin, expires_at, pending).await?.public_id))
    })
    .await
}

/// What the row behind a signed-in session says.
pub enum Entry {
    Open(Box<DeviceSession>),
    /// Somebody ended it.
    Ended,
    /// It ran out.
    Lapsed,
}

/// Looks the session up and notes its use.
pub async fn enter(account: &User, public_id: &str, remembered: bool) -> laravel::Result<Entry> {
    let Some(mut row) = find(account.id, public_id).await? else {
        return Ok(Entry::Ended);
    };
    if let Some(reason) = row.revoked_reason.as_deref() {
        let ran_out = [Reason::ExpiredIdle, Reason::ExpiredAbsolute]
            .iter()
            .any(|expired| expired.as_str() == reason);
        return Ok(if ran_out { Entry::Lapsed } else { Entry::Ended });
    }
    // Made before the account was barred or let back in.
    if row.security_version != account.security_version {
        end(row.id, Reason::Frozen).await?;
        return Ok(Entry::Ended);
    }
    let lapsed = if row.expires_at <= now() {
        Some(Reason::ExpiredAbsolute)
    } else if !row.remembered && !remembered && row.last_active_at <= idle_since() - TOUCH_SECONDS.seconds() {
        Some(Reason::ExpiredIdle)
    } else {
        None
    };
    if let Some(reason) = lapsed {
        end(row.id, reason).await?;
        return Ok(Entry::Lapsed);
    }
    if row.remembered != remembered || row.last_active_at <= now() - TOUCH_SECONDS.seconds() {
        update!(row {
            remembered: remembered,
            last_active_at: now(),
        })
        .await?;
    }

    Ok(Entry::Open(Box::new(row)))
}

/// Seconds an unused session of this row lasts, unless its browser stays signed in, and seconds
/// until it ends however busy it is. Lengths rather than times, so that a wrong clock in the
/// browser changes nothing.
pub fn deadlines(row: &DeviceSession) -> Deadlines {
    Deadlines {
        idle: (!row.remembered).then(|| laravel::config().session.lifetime.as_secs()),
        ends: u64::try_from(row.expires_at.as_second() - now().as_second()).unwrap_or(0),
    }
}

#[derive(Serialize)]
pub struct Deadlines {
    pub idle: Option<u64>,
    pub ends: u64,
}

/// The owner asked for more time: the idle deadline starts again, the absolute one stays.
pub async fn extend(user: u64, public_id: &str) -> laravel::Result<Option<DeviceSession>> {
    let Some(mut row) = find(user, public_id).await?.filter(|row| row.revoked_at.is_none()) else {
        return Ok(None);
    };
    update!(row { last_active_at: now() }).await?;

    Ok(Some(row))
}

pub async fn find(user: u64, public_id: &str) -> laravel::Result<Option<DeviceSession>> {
    DeviceSession::query()
        .filter(DeviceSession::user_id.eq(user))
        .filter(DeviceSession::public_id.eq(public_id))
        .first()
        .await
}

/// The first reason given stays.
pub async fn end(id: u64, reason: Reason) -> laravel::Result<()> {
    update!(
        DeviceSession::query()
            .filter(DeviceSession::id.eq(id))
            .filter(DeviceSession::revoked_at.is_null()) {
            revoked_at: Some(now()),
            revoked_reason: Some(reason.as_str().to_owned()),
        }
    )
    .await?;

    Ok(())
}

/// Takes back what the browser of this session was given to stay signed in with, so that a copy
/// of its cookie signs nobody in. `cookie` is its device cookie, asked where the session's row
/// names no browser.
pub async fn forget_remembered(user: u64, session: &Session, cookie: Option<&str>) -> laravel::Result<()> {
    let row = match current_id(session) {
        Some(id) => find(user, &id).await?,
        None => None,
    };
    let recorded = row.map(|row| row.device).filter(|device| !device.is_empty());
    let Some(device) = recorded.as_deref().or(cookie) else {
        return Ok(());
    };
    update!(
        LoginDevice::query()
            .filter(LoginDevice::user_id.eq(user))
            .filter(LoginDevice::device.eq(device)) {
            remember_revoked_at: Some(now()),
        }
    )
    .await?;

    Ok(())
}

/// The session of this request, where it has a row.
pub async fn end_current(user: u64, session: &Session, reason: Reason) -> laravel::Result<()> {
    if let Some(id) = current_id(session)
        && let Some(row) = find(user, &id).await?
    {
        end(row.id, reason).await?;
    }

    Ok(())
}

/// Every session of the account but `keep`.
pub async fn end_others(user: u64, keep: Option<&str>, reason: Reason) -> laravel::Result<()> {
    let mut query = DeviceSession::query()
        .filter(DeviceSession::user_id.eq(user))
        .filter(DeviceSession::revoked_at.is_null());
    if let Some(keep) = keep {
        query = query.filter(DeviceSession::public_id.ne(keep));
    }
    update!(query {
        revoked_at: Some(now()),
        revoked_reason: Some(reason.as_str().to_owned()),
    })
    .await?;

    Ok(())
}

/// Writes down what ran out by itself: the session store drops such sessions without a word.
pub async fn sweep(user: Option<u64>) -> laravel::Result<()> {
    let lapsed = [
        (Reason::ExpiredAbsolute, DeviceSession::expires_at.le(now())),
        (
            Reason::ExpiredIdle,
            DeviceSession::remembered.eq(false) & DeviceSession::last_active_at.le(idle_since()),
        ),
    ];
    for (reason, condition) in lapsed {
        let mut query = DeviceSession::query()
            .filter(DeviceSession::revoked_at.is_null())
            .filter(condition);
        if let Some(user) = user {
            query = query.filter(DeviceSession::user_id.eq(user));
        }
        update!(query {
            revoked_at: Some(now()),
            revoked_reason: Some(reason.as_str().to_owned()),
        })
        .await?;
    }

    Ok(())
}

/// Lets a waiting session in once there is room. Returns whether it still waits.
pub async fn admit(user: u64, mut row: DeviceSession) -> laravel::Result<bool> {
    db::transaction(async |_| {
        if !row.pending || is_full(user).await? {
            return Ok(row.pending);
        }
        update!(row { pending: false }).await?;

        Ok(false)
    })
    .await
}
