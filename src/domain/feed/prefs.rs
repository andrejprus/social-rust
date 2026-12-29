//! How a reader's feed opens, when they were last here and what was on their screen.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::{Tab, rank};
use crate::domain::posts::audience;
use crate::models::{FeedPreference, FeedRead, Post};

/// A pause longer than this makes the next opening a new visit.
const VISIT_GAP_MINUTES: i64 = 30;
/// How long a slice is read again when refreshing on entry is off.
const SLICE_KEPT_HOURS: i64 = 24;
/// The most posts one report marks as seen.
pub const MAX_SEEN: usize = 100;

pub const OPEN_AT: [&str; 2] = ["top", "resume"];

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// What the reader chose about their feed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub tab: String,
    pub open_at: String,
    pub remember_tab: bool,
    pub auto_refresh: bool,
    pub order_by: String,
    pub fave_share: i64,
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
    }
}

pub async fn find(user: u64) -> laravel::Result<Option<FeedPreference>> {
    FeedPreference::first_where(FeedPreference::user_id.eq(user)).await
}

async fn row(user: u64) -> laravel::Result<FeedPreference> {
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
    }))
}

/// Stores the choices; `false` where one of them is not offered.
pub async fn save(user: u64, chosen: Settings) -> laravel::Result<bool> {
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
        })
        .await?;

        Ok(true)
    })
    .await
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
    /// The card the reader was at.
    pub last_post: Option<u64>,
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
        let last_post = row.last_post_id;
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
            last_post,
        })
    })
    .await
}

/// Notes the posts that were on the screen, and the card the reader is at. Posts the reader
/// may not read are ignored; sent twice, it is counted once.
pub async fn seen(user: u64, posts: &[String], position: Option<&str>) -> laravel::Result<()> {
    let ids: Vec<String> = posts.iter().take(MAX_SEEN).cloned().collect();
    let position = position.map(str::to_owned);
    db::transaction(async |_| {
        let found = Post::query()
            .filter(col("posts.public_id").is_in(ids.clone()))
            .filter(audience::readable_by(Some(user)))
            .get()
            .await?;
        for post in found.iter() {
            FeedRead::first_or_create(
                FeedRead::user_id.eq(user) & FeedRead::post_id.eq(post.id),
                create!(FeedRead {
                    user_id: user,
                    post_id: post.id,
                    seen_at: now(),
                }),
            )
            .await?;
        }
        if let Some(post) = position
            .as_ref()
            .and_then(|position| found.iter().find(|post| post.public_id == *position))
        {
            let mut row = row(user).await?;
            update!(row {
                last_post_id: Some(post.id)
            })
            .await?;
        }

        Ok(())
    })
    .await
}
