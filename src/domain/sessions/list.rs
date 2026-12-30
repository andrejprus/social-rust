//! The owner's list of sessions, and ending one of them from it.

use laravel::model::update;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::{Reason, end, open, sweep};
use crate::domain::notifications::push;
use crate::models::{DeviceSession, LoginDevice};

/// The most ended sessions shown.
const ENDED_SHOWN: u64 = 20;
/// Used within this many minutes, a session counts as recently active.
const RECENT_MINUTES: i64 = 15;

/// A session as its owner reads it. The address is the masked one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub current: bool,
    pub browser: String,
    pub os: String,
    pub region: Option<String>,
    pub address: String,
    pub issued_at: Timestamp,
    pub last_active_at: Timestamp,
    /// When it ends if it stays unused. None for a browser that stays signed in.
    pub idle_ends_at: Option<Timestamp>,
    pub ends_at: Timestamp,
    pub remembered: bool,
    /// `recent`, `quiet` or `ended`.
    pub activity: &'static str,
    pub ended_at: Option<Timestamp>,
    pub reason: Option<String>,
}

fn view(row: DeviceSession, current: Option<&str>) -> View {
    let seconds = i64::try_from(laravel::config().session.lifetime.as_secs()).unwrap_or(i64::MAX);
    let recent = laravel::now().timestamp() - RECENT_MINUTES.minutes();
    let activity = if row.revoked_at.is_some() {
        "ended"
    } else if row.last_active_at > recent {
        "recent"
    } else {
        "quiet"
    };

    View {
        current: current == Some(row.public_id.as_str()),
        idle_ends_at: (!row.remembered && row.revoked_at.is_none()).then(|| row.last_active_at + seconds.seconds()),
        activity,
        id: row.public_id,
        browser: row.browser,
        os: row.os,
        region: row.region,
        address: row.ip_masked,
        issued_at: row.created_at,
        last_active_at: row.last_active_at,
        ends_at: row.expires_at,
        remembered: row.remembered,
        ended_at: row.revoked_at,
        reason: row.revoked_reason,
    }
}

/// The open sessions, this one first and the rest by use, then those that ended lately.
pub async fn of(user: u64, current: Option<&str>) -> laravel::Result<Vec<View>> {
    sweep(Some(user)).await?;
    let own = || DeviceSession::query().filter(DeviceSession::user_id.eq(user));
    let mut open = own()
        .filter(open())
        .latest(DeviceSession::last_active_at)
        .get()
        .await?
        .into_iter()
        .map(|row| view(row, current))
        .collect::<Vec<_>>();
    open.sort_by_key(|session| !session.current);
    let ended = own()
        .filter(DeviceSession::revoked_at.is_not_null())
        .latest(DeviceSession::revoked_at)
        .limit(ENDED_SHOWN)
        .get()
        .await?;
    open.extend(ended.into_iter().map(|row| view(row, current)));

    Ok(open)
}

/// Ends another browser's session. Its remember cookie is refused from now on, and it is no
/// longer pushed to; the account's other browsers stay as they are.
pub async fn end_remotely(user: u64, row: &DeviceSession, reason: Reason) -> laravel::Result<()> {
    end(row.id, reason).await?;
    if row.device.is_empty() {
        return Ok(());
    }
    update!(
        LoginDevice::query()
            .filter(LoginDevice::user_id.eq(user))
            .filter(LoginDevice::device.eq(&row.device)) {
            remember_revoked_at: Some(laravel::now().timestamp()),
        }
    )
    .await?;
    push::detach_device(user, &row.device).await
}
