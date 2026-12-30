//! How a reader's feed opens, when they were last here and what was on their screen.

use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use super::rank::Ranking;
use super::{Tab, rank};
use crate::domain::shared::{self, Source};
use crate::models::FeedPreference;

/// A pause longer than this makes the next opening a new visit.
const VISIT_GAP_MINUTES: i64 = 30;
/// How long a slice is read again when refreshing on entry is off.
const SLICE_KEPT_HOURS: i64 = 24;
/// The most posts one report marks as seen.
pub const MAX_SEEN: usize = 100;

pub const OPEN_AT: [&str; 2] = ["top", "resume"];
/// Posts after which the feed asks before going on; nought never asks.
pub const SESSION_LIMITS: [i64; 4] = [0, 50, 100, 200];
/// Days the history is kept; nought keeps it.
pub const HISTORY_DAYS: [i64; 5] = [0, 7, 30, 90, 365];

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// What the reader chose about their feed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub tab: String,
    pub open_at: String,
    pub remember_tab: bool,
    pub auto_refresh: bool,
    pub order_by: String,
    pub fave_share: i64,
    pub session_limit: i64,
    pub history_private: bool,
    pub history_days: i64,
    pub keys: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tab: Tab::All.as_str().to_owned(),
            open_at: "top".to_owned(),
            remember_tab: false,
            auto_refresh: true,
            order_by: "newest".to_owned(),
            fave_share: 100,
            session_limit: 100,
            history_private: false,
            history_days: 90,
            keys: true,
        }
    }
}

impl Settings {
    /// Whether every value is one that is offered.
    pub fn offered(&self) -> bool {
        Tab::parse(&self.tab).is_some()
            && OPEN_AT.contains(&self.open_at.as_str())
            && rank::ORDERS.contains(&self.order_by.as_str())
            && rank::SHARES.contains(&self.fave_share)
            && SESSION_LIMITS.contains(&self.session_limit)
            && HISTORY_DAYS.contains(&self.history_days)
    }
}

pub async fn find(user: u64) -> laravel::Result<Option<FeedPreference>> {
    FeedPreference::first_where(FeedPreference::user_id.eq(user)).await
}

/// Whether `zone` names a time zone.
pub fn known_zone(zone: &str) -> bool {
    now().in_tz(zone).is_ok()
}

pub(super) async fn row(user: u64) -> laravel::Result<FeedPreference> {
    let usual = Settings::default();

    FeedPreference::first_or_create(
        FeedPreference::user_id.eq(user),
        create!(FeedPreference {
            user_id: user,
            tab: usual.tab,
            open_at: usual.open_at,
            remember_tab: usual.remember_tab,
            auto_refresh: usual.auto_refresh,
            order_by: usual.order_by,
            fave_share: usual.fave_share,
            welcome_seen: false,
        }),
    )
    .await
}

pub async fn settings(user: u64) -> laravel::Result<Settings> {
    Ok(find(user).await?.map_or_else(Settings::default, |row| Settings {
        tab: row.tab,
        open_at: row.open_at,
        remember_tab: row.remember_tab,
        auto_refresh: row.auto_refresh,
        order_by: row.order_by,
        fave_share: row.fave_share,
        session_limit: row.session_limit,
        history_private: row.history_private,
        history_days: row.history_days,
        keys: row.keys,
    }))
}

/// [`settings`] for pages that only show them.
pub async fn cached_settings(user: u64) -> laravel::Result<Settings> {
    let sources = [Source::Own(user)];

    shared::remember(user, "feed-settings", &sources, shared::CHOICES_MINUTES, || {
        settings(user)
    })
    .await
}

/// Stores the choices; `false` where one of them is not offered.
pub async fn save(user: u64, chosen: Settings) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(user), async {
        if !chosen.offered() {
            return Ok(false);
        }
        db::transaction(async |_| {
            let mut row = row(user).await?;
            update!(row {
                tab: chosen.tab.clone(),
                open_at: chosen.open_at.clone(),
                remember_tab: chosen.remember_tab,
                auto_refresh: chosen.auto_refresh,
                order_by: chosen.order_by.clone(),
                fave_share: chosen.fave_share,
                session_limit: chosen.session_limit,
                history_private: chosen.history_private,
                history_days: chosen.history_days,
                keys: chosen.keys,
            })
            .await?;

            Ok(true)
        })
        .await
    })
    .await
}

/// The zone the reader's days are told in.
pub async fn zone(user: u64) -> laravel::Result<String> {
    Ok(find(user)
        .await?
        .map(|row| row.zone)
        .filter(|zone| known_zone(zone))
        .unwrap_or_else(|| "UTC".to_owned()))
}

/// The card the reader was at in each feed, by the name of the feed.
pub fn places(row: &FeedPreference) -> HashMap<String, u64> {
    serde_json::from_str(&row.last_posts).unwrap_or_default()
}

/// The card the reader was at in `tab`. A place noted before each feed had its own belongs to
/// the feed the reader opens with.
pub async fn place(user: u64, tab: Tab) -> laravel::Result<Option<u64>> {
    let Some(row) = find(user).await? else {
        return Ok(None);
    };
    let places = places(&row);

    Ok(match places.is_empty() {
        true => row.last_post_id.filter(|_| row.tab == tab.as_str()),
        false => places.get(tab.as_str()).copied(),
    })
}

/// What opening the feed found.
#[derive(Clone, Copy, Debug)]
pub struct Visit {
    /// The end of the visit before this one.
    pub previous: Option<Timestamp>,
    /// Nobody was here before: the welcome is open.
    pub first: bool,
    /// The moment the feed is read at.
    pub slice: Timestamp,
}

/// Records that the feed was opened. `fresh` asks for the newest whatever the settings say.
pub async fn visit(user: u64, fresh: bool) -> laravel::Result<Visit> {
    db::transaction(async |_| {
        let mut row = row(user).await?;
        let at = now();
        let again = row
            .last_visit_at
            .is_some_and(|last| last > at - VISIT_GAP_MINUTES.minutes());
        let previous = if again {
            row.previous_visit_at
        } else {
            row.last_visit_at
        };
        let slice = row
            .slice_at
            .filter(|_| !row.auto_refresh && !fresh)
            .filter(|slice| *slice > at - SLICE_KEPT_HOURS.hours())
            .unwrap_or(at);
        let first = !row.welcome_seen;
        update!(row {
            slice_at: Some(slice),
            last_visit_at: Some(at),
            previous_visit_at: previous,
            welcome_seen: true,
        })
        .await?;

        Ok(Visit {
            previous,
            first,
            slice,
        })
    })
    .await
}

fn read(stored: &str) -> Ranking {
    serde_json::from_str(stored).unwrap_or_default()
}

/// The priorities the reader saved, the ones before them and the second set.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Priorities {
    pub saved: Ranking,
    pub previous: Option<Ranking>,
    pub alternative: Option<Ranking>,
}

pub async fn priorities(user: u64) -> laravel::Result<Priorities> {
    Ok(find(user).await?.map_or_else(Priorities::default, |row| Priorities {
        saved: read(&row.ranking),
        previous: row.ranking_previous.as_deref().map(read),
        alternative: row.ranking_alt.as_deref().map(read),
    }))
}

/// [`priorities`] for pages that only show them.
pub async fn cached_priorities(user: u64) -> laravel::Result<Priorities> {
    let sources = [Source::Own(user)];

    shared::remember(user, "feed-priorities", &sources, shared::CHOICES_MINUTES, || {
        priorities(user)
    })
    .await
}

/// Saves new priorities, keeping the ones they replace. `false` where a value is not offered.
pub async fn prioritise(user: u64, chosen: Ranking) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(user), async {
        if !chosen.offered() {
            return Ok(false);
        }
        db::transaction(async |_| {
            let mut row = row(user).await?;
            if read(&row.ranking) == chosen {
                return Ok(true);
            }
            let held = row.ranking.clone();
            let chosen = serde_json::to_string(&chosen)?;
            update!(row {
                ranking: chosen,
                ranking_previous: Some(held),
            })
            .await?;

            Ok(true)
        })
        .await
    })
    .await
}

/// Takes the last change back, once. `false` where there is none to take back.
pub async fn undo_priorities(user: u64) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(user), async {
        db::transaction(async |_| {
            let mut row = row(user).await?;
            let Some(previous) = row.ranking_previous.clone() else {
                return Ok(false);
            };
            update!(row {
                ranking: previous,
                ranking_previous: None,
            })
            .await?;

            Ok(true)
        })
        .await
    })
    .await
}

/// Keeps a second set of priorities to compare the saved one with.
pub async fn keep_alternative(user: u64, chosen: Ranking) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(user), async {
        if !chosen.offered() {
            return Ok(false);
        }
        db::transaction(async |_| {
            let mut row = row(user).await?;
            let chosen = serde_json::to_string(&chosen)?;
            update!(row {
                ranking_alt: Some(chosen)
            })
            .await?;

            Ok(true)
        })
        .await
    })
    .await
}
