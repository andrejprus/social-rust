//! The list a person reads. One condition decides what is theirs to see, and the list, the
//! counter and every action on a single row share it.

use laravel::db::{Condition, col};
use laravel::model::update;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::access::{self, Standing};
use super::{Kind, Topic, delivery, settings};
use crate::domain::blocking;
use crate::domain::friends::PersonSummary;
use crate::domain::scroll::Scrolled;
use crate::domain::shared::{self, Source};
use crate::models::Notification;

const PER_PAGE: u64 = 20;
/// How many the panel of the header shows.
pub const PANEL: u64 = 8;
/// Above this the counter only says that there are more.
pub const COUNT_LIMIT: u64 = 100;
/// The most pinned events shown above the history.
const PINNED: u64 = 50;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// Every row that is the reader's to know of: their own, not deleted, and from nobody blocked
/// either way or quieted.
fn theirs(user: u64) -> Condition {
    owned(user) & col("notifications.listed").eq(true)
}

/// `theirs` with what reaches them only by mail or push, which its link still opens.
fn owned(user: u64) -> Condition {
    let (mine, others) = blocking::hidden_from(user);
    let actor = || col("notifications.actor_id");

    col("notifications.user_id").eq(user)
        & col("notifications.deleted_at").is_null()
        & (actor().is_null()
            | (!actor().is_in(mine) & !actor().is_in(others) & !actor().is_in(blocking::quieted_ids(user))))
}

fn due() -> Condition {
    col("notifications.snoozed_until").is_null() | col("notifications.snoozed_until").le(now())
}

/// What the list and the counter hold now.
fn shown(user: u64) -> Condition {
    theirs(user) & due()
}

async fn count_unread(user: u64) -> laravel::Result<u64> {
    let found = Notification::query()
        .filter(shown(user) & col("notifications.read_at").is_null())
        .count()
        .await?;

    Ok(found.min(COUNT_LIMIT))
}

/// The number on the bell, kept in the cache until something changes it. SQLite holds the
/// truth; a postponed event comes back within the minute the number is kept.
pub async fn unread(user: u64) -> laravel::Result<u64> {
    let sources = [Source::Inbox(user), Source::Own(user), Source::Graph];

    shared::remember(user, "notification-unread", &sources, shared::NUMBERS_MINUTES, || {
        count_unread(user)
    })
    .await
}

/// What to show of the list. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    /// `new` or `snoozed`.
    pub status: String,
    pub topic: String,
    /// What the event points at.
    pub source: String,
    /// `high`.
    pub priority: String,
    /// The events of one post.
    pub group: String,
}

/// The sources a filter offers, and what each stands for in storage.
pub const SOURCES: [(&str, &[&str]); 4] = [
    ("posts", &["post", "comment", "promotion"]),
    ("people", &["person", "follow"]),
    ("requests", &["friend_request", "introduction"]),
    ("account", &["security_notice", "account", "handle_dispute"]),
];

fn matching(user: u64, filters: &Filters) -> Condition {
    let nothing = || col("notifications.id").is_null();
    let mut wanted = theirs(user);
    wanted = match filters.status.as_str() {
        "" => wanted & due(),
        "new" => wanted & due() & col("notifications.read_at").is_null(),
        "snoozed" => wanted & col("notifications.snoozed_until").gt(now()),
        _ => wanted & nothing(),
    };
    if !filters.topic.is_empty() {
        wanted = match Topic::parse(&filters.topic) {
            Some(topic) => wanted & col("notifications.topic").eq(topic.as_str()),
            None => wanted & nothing(),
        };
    }
    if !filters.source.is_empty() {
        wanted = match SOURCES.iter().find(|(name, _)| *name == filters.source) {
            Some((_, types)) => wanted & col("notifications.source_type").is_in(types.to_vec()),
            None => wanted & nothing(),
        };
    }
    wanted = match filters.priority.as_str() {
        "" => wanted,
        "high" => wanted & col("notifications.priority").ge(2_i64),
        _ => wanted & nothing(),
    };
    if !filters.group.is_empty() {
        wanted &= col("notifications.group_key").eq(filters.group.as_str());
    }

    wanted
}

/// How many match the filters.
pub async fn count(user: u64, filters: &Filters) -> laravel::Result<u64> {
    Notification::query().filter(matching(user, filters)).count().await
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: u64,
    pub kind: String,
    pub direct: bool,
    pub reason: String,
    /// The calendar day in the reader's zone, and `today` or `yesterday` where it is one.
    pub day: Date,
    pub day_name: Option<&'static str>,
    pub occurred_at: Timestamp,
    pub unread: bool,
    /// Not looked at yet.
    pub fresh: bool,
    pub important: bool,
    pub pinned: bool,
    pub snoozed_until: Option<Timestamp>,
    pub deadline_at: Option<Timestamp>,
    /// Absent where the source is, or where nobody is named.
    pub actor: Option<PersonSummary>,
    /// Whether the source can still be opened.
    pub available: bool,
    pub snippet: Option<String>,
    pub standing: Option<Standing>,
    /// The key of the events of one post, to show them together.
    pub group: Option<String>,
}

async fn present(user: u64, rows: Vec<Notification>) -> laravel::Result<Vec<Row>> {
    let zone = settings::of(user).await?.timezone;
    let day_of = |at: Timestamp| at.in_tz(&zone).or_else(|_| at.in_tz("UTC")).map(|local| local.date());
    let today = day_of(now())?;
    let yesterday = today.checked_sub(1.day())?;
    let mut found = Vec::new();
    for row in rows {
        let source = access::resolve(user, &row).await?;
        let actor = match row.actor_id.filter(|_| source.is_some()) {
            Some(actor) => access::actor(user, actor).await?,
            None => None,
        };
        let day = day_of(row.occurred_at)?;
        let snippet = source.as_ref().and_then(|source| source.snippet.clone());
        let standing = source.as_ref().and_then(|source| source.standing);
        found.push(Row {
            id: row.id,
            kind: row.kind,
            direct: row.direct,
            reason: row.reason,
            day,
            day_name: match day {
                day if day == today => Some("today"),
                day if day == yesterday => Some("yesterday"),
                _ => None,
            },
            occurred_at: row.occurred_at,
            unread: row.read_at.is_none(),
            fresh: row.seen_at.is_none(),
            important: row.priority >= 2,
            pinned: row.pinned_at.is_some(),
            snoozed_until: row.snoozed_until.filter(|until| *until > now()),
            deadline_at: row.deadline_at,
            actor,
            available: source.is_some(),
            snippet,
            standing,
            group: Some(row.group_key).filter(|group| group.starts_with("post:")),
        });
    }

    Ok(found)
}

/// The history, newest first, without what is pinned above it.
pub async fn list(user: u64, filters: &Filters, cursor: Option<String>) -> laravel::Result<Scrolled<Row>> {
    let rows = Notification::query()
        .filter(matching(user, filters) & col("notifications.pinned_at").is_null())
        .order_by(Notification::occurred_at.desc())
        .order_by(Notification::id.desc())
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let data = present(user, rows.into_items().into_iter().collect()).await?;

    Ok(Scrolled {
        data,
        current: cursor,
        next,
    })
}

pub async fn pinned(user: u64, filters: &Filters) -> laravel::Result<Vec<Row>> {
    let rows = Notification::query()
        .filter(matching(user, filters) & col("notifications.pinned_at").is_not_null())
        .order_by(col("notifications.pinned_at").desc())
        .limit(PINNED)
        .get()
        .await?;

    present(user, rows.into_iter().collect()).await
}

/// The latest events, pinned or not.
pub async fn latest(user: u64) -> laravel::Result<Vec<Row>> {
    let rows = Notification::query()
        .filter(shown(user))
        .order_by(Notification::occurred_at.desc())
        .order_by(Notification::id.desc())
        .limit(PANEL)
        .get()
        .await?;

    present(user, rows.into_iter().collect()).await
}

/// One row of the reader's own, postponed ones included.
pub async fn find(user: u64, id: u64) -> laravel::Result<Option<Notification>> {
    Notification::query()
        .filter(owned(user) & col("notifications.id").eq(id))
        .first()
        .await
}

async fn changed(user: u64) -> laravel::Result<()> {
    shared::changed(Source::Inbox(user)).await
}

/// Marks one read or brings it back to the unread. The first reading keeps its time. `false`
/// where there is no such row of theirs.
pub async fn set_read(user: u64, id: u64, read: bool) -> laravel::Result<bool> {
    let Some(mut row) = find(user, id).await? else {
        return Ok(false);
    };
    let at = read.then(|| row.read_at.unwrap_or_else(now));
    let seen = Some(row.seen_at.unwrap_or_else(now));
    update!(row {
        read_at: at,
        seen_at: seen
    })
    .await?;
    changed(user).await?;

    Ok(true)
}

/// Marks read everything that happened up to `until`: what arrived since stays unread.
pub async fn read_all(user: u64, until: Timestamp) -> laravel::Result<()> {
    let wanted = || shown(user) & col("notifications.occurred_at").le(until);
    update!(
        Notification::query().filter(wanted() & col("notifications.seen_at").is_null()) {
            seen_at: Some(now()),
        }
    )
    .await?;
    update!(
        Notification::query().filter(wanted() & col("notifications.read_at").is_null()) {
            read_at: Some(now()),
        }
    )
    .await?;

    changed(user).await
}

/// What was read lately, so that a browser can close the alerts it still shows of it.
pub async fn read_lately(user: u64) -> laravel::Result<Vec<u64>> {
    let rows = Notification::query()
        .filter(Notification::user_id.eq(user))
        .filter(col("notifications.read_at").gt(now() - 24.hours()))
        .order_by(col("notifications.read_at").desc())
        .limit(50)
        .get()
        .await?;

    Ok(rows.into_iter().map(|row| row.id).collect())
}

/// Takes the dot off what has been on screen. Ids that are not theirs are passed over.
pub async fn seen(user: u64, ids: Vec<u64>) -> laravel::Result<()> {
    update!(
        Notification::query()
            .filter(col("notifications.user_id").eq(user) & col("notifications.id").is_in(ids))
            .filter(col("notifications.seen_at").is_null()) {
            seen_at: Some(now()),
        }
    )
    .await?;

    Ok(())
}

/// Puts an event away until then, or with `None` brings it back.
pub async fn snooze(user: u64, id: u64, until: Option<Timestamp>) -> laravel::Result<bool> {
    let Some(mut row) = find(user, id).await? else {
        return Ok(false);
    };
    update!(row { snoozed_until: until }).await?;
    delivery::remind(row.id, until).await?;
    changed(user).await?;

    Ok(true)
}

pub async fn pin(user: u64, id: u64, pinned: bool) -> laravel::Result<bool> {
    let Some(mut row) = find(user, id).await? else {
        return Ok(false);
    };
    let at = pinned.then(|| row.pinned_at.unwrap_or_else(now));
    update!(row { pinned_at: at }).await?;

    Ok(true)
}

/// Removes the reader's own copy. The row stays, so that the same event told again does not
/// bring it back.
pub async fn delete(user: u64, id: u64) -> laravel::Result<bool> {
    let Some(mut row) = find(user, id).await? else {
        return Ok(false);
    };
    update!(row {
        deleted_at: Some(now())
    })
    .await?;
    changed(user).await?;

    Ok(true)
}

/// Whether the kind takes an answer from its card.
pub fn answerable(kind: &str) -> bool {
    [Kind::FriendRequest, Kind::Introduction, Kind::FollowRequest]
        .iter()
        .any(|answerable| answerable.name() == kind)
}
