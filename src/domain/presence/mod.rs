//! Who is online. A browser holds a lease in the cache (Redis), one for each open session, that
//! runs out by itself; the database keeps only what the owner chose. Who may see a status is
//! asked before anything is read, and everybody who may not gets the same answer as for an
//! account that does not exist.

use std::collections::{HashMap, HashSet};

use laravel::db::col;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use laravel::{cache, db};
use serde::{Deserialize, Serialize};

use crate::domain::privacy::{self, lists};
use crate::domain::{accounts, blocking, sessions};
use crate::models::{DeviceSession, LoginDevice, PresenceExclusion, PresenceSetting, Profile, User};

/// The subject under which the chosen circles are kept.
pub const SUBJECT: &str = "presence";
pub const AUDIENCES: [&str; 4] = ["members", "friends", "circles", "only_me"];
pub const MANUAL: [&str; 4] = ["online", "busy", "away", "invisible"];
pub const REASONS: [&str; 7] = ["meeting", "lunch", "focus", "commute", "vacation", "sick", "family"];
/// Minutes a status set by hand may hold; 0 until it is changed.
pub const HOLDS: [i64; 4] = [0, 30, 60, 240];
/// The most statuses one request reads.
pub const MAX_ASKED: usize = 30;
/// How long a browser that stops answering still counts. Three missed heartbeats.
const LEASE_SECONDS: i64 = 150;
/// Input this recent reads as online, older as away.
const ACTIVE_SECONDS: i64 = 300;
/// How long the last activity is remembered, to say roughly when.
const LAST_DAYS: i64 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Lease {
    /// The last input in this browser, in seconds.
    active: i64,
}

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn lease_key(user: u64, session: &str) -> String {
    format!("presence:lease:{user}:{session}")
}

fn last_key(user: u64) -> String {
    format!("presence:last:{user}")
}

pub async fn settings(user: u64) -> laravel::Result<Option<PresenceSetting>> {
    PresenceSetting::first_where(PresenceSetting::user_id.eq(user)).await
}

/// The status set by hand, unless its time is over.
pub fn manual(row: &PresenceSetting) -> Option<&str> {
    row.manual
        .as_deref()
        .filter(|_| row.manual_until.is_none_or(|until| until > now()))
}

/// One heartbeat of a signed-in browser. `idle` is how long ago its last input was: a tab that
/// is only connected moves nothing forward.
pub async fn beat(user: u64, session: &str, device: &str, idle: i64) -> laravel::Result<()> {
    let hidden = LoginDevice::query()
        .filter(LoginDevice::user_id.eq(user) & LoginDevice::device.eq(device))
        .first()
        .await?
        .is_some_and(|row| row.presence_hidden);
    let key = lease_key(user, session);
    if hidden {
        cache::forget(&key).await?;
        return Ok(());
    }
    let at = now().as_second();
    let mut active = at - idle.clamp(0, 24 * 60 * 60);
    // Another tab of the same browser may have seen input more lately.
    if let Some(lease) = cache::get::<Lease>(&key).await? {
        active = active.max(lease.active);
    }
    cache::put(&key, &Lease { active }, LEASE_SECONDS.seconds()).await?;

    let invisible = settings(user)
        .await?
        .is_some_and(|row| manual(&row) == Some("invisible"));
    if !invisible {
        cache::put(&last_key(user), &active, (LAST_DAYS * 24).hours()).await?;
    }

    Ok(())
}

/// Drops the lease of a session that ends, so that nothing of it lingers. It would not be read
/// anyway: only open sessions are.
pub async fn forget(user: u64, session: &str) -> laravel::Result<()> {
    cache::forget(&lease_key(user, session)).await?;

    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Online,
    Busy,
    Away,
    Offline,
    /// Hidden, blocked, invisible or nobody at all.
    Unknown,
}

/// How long ago somebody was last there, never the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Seen {
    Hour,
    Today,
    Week,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Status {
    pub state: State,
    pub seen: Option<Seen>,
    /// Why the owner is away or busy, from the fixed list.
    pub reason: Option<String>,
}

impl Status {
    const UNKNOWN: Self = Self {
        state: State::Unknown,
        seen: None,
        reason: None,
    };
}

fn rounded(last: i64, at: i64) -> Option<Seen> {
    match at - last {
        ..3600 => Some(Seen::Hour),
        3600..86_400 => Some(Seen::Today),
        86_400..604_800 => Some(Seen::Week),
        _ => None,
    }
}

/// Whether `time` falls inside the owner's hours, asked on their own clock, so a change of
/// daylight saving time needs no special case. A span that ends before it starts runs over
/// midnight and belongs to the day it starts on.
pub fn in_schedule(row: &PresenceSetting, time: Timestamp) -> bool {
    let Ok(local) = time.in_tz(&row.timezone).or_else(|_| time.in_tz("UTC")) else {
        return true;
    };
    let today = i64::from(local.weekday().to_monday_zero_offset());
    let yesterday = (today + 6) % 7;
    let minute = i64::from(local.hour()) * 60 + i64::from(local.minute());
    let on = |day: i64| row.schedule_days & (1 << day) != 0;
    let (from, to) = (row.schedule_from, row.schedule_to);

    if from == to {
        on(today)
    } else if from < to {
        on(today) && (from..to).contains(&minute)
    } else {
        (on(today) && minute >= from) || (on(yesterday) && minute < to)
    }
}

/// Whether `viewer` may see the status of `owner` at all.
async fn may_see(viewer: u64, owner: u64, row: Option<&PresenceSetting>) -> laravel::Result<bool> {
    if viewer == owner {
        return Ok(true);
    }
    let Some(row) = row.filter(|row| row.audience != "only_me") else {
        return Ok(false);
    };
    let relation = privacy::relation(owner, Some(viewer)).await?;
    if relation.blocked || relation.restricted {
        return Ok(false);
    }

    Ok(match row.audience.as_str() {
        "members" => true,
        "friends" => relation.friend,
        "circles" => {
            let chosen = lists::allowed(owner, SUBJECT).await?;
            relation.lists.iter().any(|circle| chosen.contains(circle))
        }
        _ => false,
    })
}

/// The status of each of `ids` as `viewer` is told it. Every id asked about is answered.
pub async fn statuses(viewer: u64, ids: &[u64]) -> laravel::Result<HashMap<u64, Status>> {
    let ids: Vec<u64> = ids.iter().copied().collect::<HashSet<_>>().into_iter().collect();
    let mut found: HashMap<u64, Status> = ids.iter().map(|id| (*id, Status::UNKNOWN)).collect();
    let people = User::query().filter(col("users.id").is_in(ids.clone())).get().await?;
    let finished: HashSet<u64> = Profile::query()
        .filter(Profile::user_id.is_in(ids.clone()))
        .get()
        .await?
        .iter()
        .map(|profile| profile.user_id)
        .collect();
    let rows: HashMap<u64, PresenceSetting> = PresenceSetting::query()
        .filter(PresenceSetting::user_id.is_in(ids.clone()))
        .get()
        .await?
        .into_iter()
        .map(|row| (row.user_id, row))
        .collect();
    let excluded: HashSet<u64> = PresenceExclusion::query()
        .filter(PresenceExclusion::excluded_id.eq(viewer))
        .filter(PresenceExclusion::user_id.is_in(ids.clone()))
        .get()
        .await?
        .iter()
        .map(|row| row.user_id)
        .collect();

    let mut shown = Vec::new();
    for person in people.iter() {
        let row = rows.get(&person.id);
        if !accounts::is_visible(person)
            || !finished.contains(&person.id)
            || excluded.contains(&person.id)
            || (person.id != viewer && row.and_then(manual) == Some("invisible"))
            || !may_see(viewer, person.id, row).await?
        {
            continue;
        }
        shown.push(person.id);
    }

    let open = DeviceSession::query()
        .filter(DeviceSession::user_id.is_in(shown.clone()))
        .filter(DeviceSession::pending.eq(false))
        .filter(sessions::open())
        .get()
        .await?;
    let open: Vec<&DeviceSession> = open.iter().collect();
    let hidden: HashSet<(u64, String)> = LoginDevice::query()
        .filter(LoginDevice::user_id.is_in(shown.clone()))
        .filter(LoginDevice::presence_hidden.eq(true))
        .get()
        .await?
        .iter()
        .map(|row| (row.user_id, row.device.clone()))
        .collect();
    let counted: Vec<&&DeviceSession> = open
        .iter()
        .filter(|row| !hidden.contains(&(row.user_id, row.device.clone())))
        .collect();
    let leases: Vec<Option<Lease>> = if counted.is_empty() {
        Vec::new()
    } else {
        cache::many(
            counted
                .iter()
                .map(|row| lease_key(row.user_id, &row.public_id))
                .collect::<Vec<_>>(),
        )
        .await?
    };
    // The latest input over all the browsers that still answer.
    let mut active: HashMap<u64, i64> = HashMap::new();
    for (row, lease) in counted.iter().zip(leases) {
        if let Some(lease) = lease {
            let latest = active.entry(row.user_id).or_insert(lease.active);
            *latest = (*latest).max(lease.active);
        }
    }

    let time = now();
    let away: Vec<u64> = shown.iter().copied().filter(|id| !active.contains_key(id)).collect();
    let last: HashMap<u64, i64> = if away.is_empty() {
        HashMap::new()
    } else {
        let read: Vec<Option<i64>> = cache::many(away.iter().map(|id| last_key(*id)).collect::<Vec<_>>()).await?;
        away.into_iter()
            .zip(read)
            .filter_map(|(id, last)| Some((id, last?)))
            .collect()
    };
    for id in shown {
        let row = rows.get(&id);
        let by_hand = row.and_then(manual);
        let live = active.get(&id);
        let state = match (by_hand, live) {
            (Some("busy"), _) => State::Busy,
            (Some("away"), _) => State::Away,
            // Set by hand or not, only a browser that answers reads as online.
            (Some("online"), Some(_)) => State::Online,
            (_, Some(at)) => {
                let outside = row.is_some_and(|row| row.schedule_enabled && !in_schedule(row, time));
                if !outside && time.as_second() - at < ACTIVE_SECONDS {
                    State::Online
                } else {
                    State::Away
                }
            }
            (_, None) => State::Offline,
        };
        let seen = match state {
            State::Offline => last.get(&id).and_then(|last| rounded(*last, time.as_second())),
            _ => None,
        };
        let reason = row
            .filter(|_| matches!(by_hand, Some("busy" | "away")))
            .and_then(|row| row.manual_reason.clone());
        found.insert(id, Status { state, seen, reason });
    }

    Ok(found)
}

/// What the owner saves on the settings screen.
pub struct Choices {
    pub audience: String,
    pub circles: Vec<u64>,
    pub schedule_enabled: bool,
    pub schedule_days: i64,
    pub schedule_from: i64,
    pub schedule_to: i64,
    pub timezone: String,
}

/// The owner's row, made with the safe defaults on first use.
async fn row(user: u64) -> laravel::Result<PresenceSetting> {
    if let Some(row) = settings(user).await? {
        return Ok(row);
    }
    let created = create!(PresenceSetting {
        user_id: user,
        audience: "only_me",
        schedule_days: 31,
        schedule_from: 540,
        schedule_to: 1080,
        timezone: "UTC",
    })
    .await;

    match created {
        Err(error) if db::is_unique_violation(&error) => Ok(settings(user).await?.expect("just stored")),
        other => other,
    }
}

/// The caller has checked that the values are offered ones and the circles the owner's.
pub async fn save(user: u64, choices: Choices) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut row = row(user).await?;
        update!(row {
            audience: choices.audience.clone(),
            schedule_enabled: choices.schedule_enabled,
            schedule_days: choices.schedule_days,
            schedule_from: choices.schedule_from,
            schedule_to: choices.schedule_to,
            timezone: choices.timezone.clone(),
        })
        .await?;
        lists::set_allowed(user, SUBJECT, &choices.circles).await
    })
    .await
}

/// Sets or clears the status by hand. `minutes` is one of [`HOLDS`].
pub async fn set_manual(user: u64, status: Option<&str>, reason: Option<&str>, minutes: i64) -> laravel::Result<()> {
    let mut row = row(user).await?;
    let until = (status.is_some() && minutes > 0).then(|| now() + minutes.minutes());
    let reason = reason.filter(|_| matches!(status, Some("busy" | "away")));
    update!(row {
        manual: status.map(str::to_owned),
        manual_reason: reason.map(str::to_owned),
        manual_until: until,
    })
    .await?;
    if status == Some("invisible") {
        cache::forget(&last_key(user)).await?;
    }

    Ok(())
}

pub async fn excluded(user: u64) -> laravel::Result<Vec<u64>> {
    Ok(PresenceExclusion::query()
        .filter(PresenceExclusion::user_id.eq(user))
        .order_by(PresenceExclusion::id)
        .get()
        .await?
        .iter()
        .map(|row| row.excluded_id)
        .collect())
}

pub async fn exclude(user: u64, other: u64) -> laravel::Result<()> {
    if user == other || blocking::between(user, other).await? {
        return Ok(());
    }
    PresenceExclusion::first_or_create(
        PresenceExclusion::user_id.eq(user) & PresenceExclusion::excluded_id.eq(other),
        create!(PresenceExclusion {
            user_id: user,
            excluded_id: other,
        }),
    )
    .await?;

    Ok(())
}

pub async fn include(user: u64, other: u64) -> laravel::Result<()> {
    PresenceExclusion::query()
        .filter(PresenceExclusion::user_id.eq(user) & PresenceExclusion::excluded_id.eq(other))
        .delete()
        .await?;

    Ok(())
}

/// Leaves one of the owner's signed-in browsers out of the status, or counts it again.
pub async fn hide_device(user: u64, session: &str, hidden: bool) -> laravel::Result<bool> {
    let Some(row) = sessions::find(user, session).await? else {
        return Ok(false);
    };
    let mut device = LoginDevice::first_or_create(
        LoginDevice::user_id.eq(user) & LoginDevice::device.eq(row.device.clone()),
        create!(LoginDevice {
            user_id: user,
            device: row.device.clone(),
        }),
    )
    .await?;
    update!(device {
        presence_hidden: hidden
    })
    .await?;
    if hidden {
        forget(user, session).await?;
    }

    Ok(true)
}

/// One of the owner's signed-in browsers, as the status settings show it.
#[derive(Debug, Serialize)]
pub struct Browser {
    pub id: String,
    pub browser: String,
    pub os: String,
    /// Left out of the status on the owner's wish.
    pub hidden: bool,
    /// It answered lately. A browser that lost its connection stays signed in and stops
    /// answering; one that was signed out is not listed at all.
    pub live: bool,
}

pub async fn browsers(user: u64) -> laravel::Result<Vec<Browser>> {
    let open = DeviceSession::query()
        .filter(DeviceSession::user_id.eq(user) & DeviceSession::pending.eq(false))
        .filter(sessions::open())
        .latest(DeviceSession::last_active_at)
        .get()
        .await?;
    let devices = LoginDevice::query().filter(LoginDevice::user_id.eq(user)).get().await?;
    let mut browsers = Vec::new();
    for row in open.iter() {
        browsers.push(Browser {
            hidden: devices
                .iter()
                .any(|device| device.device == row.device && device.presence_hidden),
            live: cache::get::<Lease>(&lease_key(user, &row.public_id)).await?.is_some(),
            id: row.public_id.clone(),
            browser: row.browser.clone(),
            os: row.os.clone(),
        });
    }

    Ok(browsers)
}
