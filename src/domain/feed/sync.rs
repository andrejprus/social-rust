//! What changed since a page was drawn. The log says only that a post changed; whether the
//! reader may read it, and what it says now, is asked afresh every time, so that a block, an
//! ended friendship or a narrower audience counts too.

use std::collections::{HashMap, HashSet};

use laravel::db::col;
use laravel::model::create;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::scope::Scope;
use super::window::{self, Arrangement, Filters, Item};
use super::{Tab, prefs, rules};
use crate::domain::friends::{self, PersonSummary};
use crate::domain::posts::view::{self, View};
use crate::models::{FeedChange, Post};

/// The most cards of one screen that are checked.
pub const MAX_SHOWN: usize = 500;
/// More new posts than this are not slipped in above: the feed is read again.
const MAX_REVEALED: u64 = 20;
const AUTHORS: usize = 3;
/// How long the log reaches back.
const KEPT_DAYS: i64 = 30;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// Writes down that a post changed.
pub async fn record(post: u64, kind: &str) -> laravel::Result<()> {
    // Its words may be others now, so the reader's rules look at it again.
    if kind != "counters" {
        rules::forget(post).await?;
    }
    create!(FeedChange {
        post_id: post,
        kind: kind.to_owned(),
    })
    .await?;

    Ok(())
}

/// Whether the publication of that moment is in the log already.
pub(crate) async fn announced(post: u64, published_at: Timestamp) -> laravel::Result<bool> {
    FeedChange::query()
        .filter(FeedChange::post_id.eq(post))
        .filter(FeedChange::kind.eq("published"))
        .filter(FeedChange::created_at.ge(published_at))
        .exists()
        .await
}

async fn edge(newest: bool) -> laravel::Result<u64> {
    let query = FeedChange::query();
    let query = match newest {
        true => query.order_by(FeedChange::id.desc()),
        false => query.order_by(FeedChange::id),
    };

    Ok(query.first().await?.map_or(0, |row| row.id))
}

/// The number of the latest change.
pub async fn latest() -> laravel::Result<u64> {
    edge(true).await
}

/// Drops what is too old to matter, keeping the newest so that numbers only grow.
pub async fn purge() -> laravel::Result<()> {
    let latest = latest().await?;
    FeedChange::query()
        .filter(col("feed_changes.created_at").lt(now() - (KEPT_DAYS * 24).hours()))
        .filter(col("feed_changes.id").lt(latest))
        .delete()
        .await?;

    Ok(())
}

/// What an open page asks about.
#[derive(Debug)]
pub struct Check {
    pub tab: Tab,
    pub filters: Filters,
    /// The last change the page knows of.
    pub after: u64,
    /// Posts out later than this are new to the page.
    pub since: Timestamp,
    /// The cards it shows.
    pub shown: Vec<String>,
    /// Asks for the new posts themselves.
    pub reveal: bool,
}

#[derive(Debug, Serialize)]
pub struct Fresh {
    pub count: u64,
    pub authors: Vec<PersonSummary>,
}

#[derive(Debug, Serialize)]
pub struct Patch {
    pub id: String,
    pub post: View,
}

#[derive(Debug, Serialize)]
pub struct Delta {
    pub seq: u64,
    /// Changes were lost: the page reads the feed again.
    pub refresh: bool,
    pub fresh: Fresh,
    /// The new posts, where they were asked for and are few enough.
    pub items: Option<Vec<Item>>,
    /// Where the next check starts, once the new posts are on the page.
    pub since: Option<String>,
    /// Cards that may not be shown any more.
    pub gone: Vec<String>,
    pub revised: Vec<Patch>,
    pub counters: Vec<Patch>,
    /// Other feeds with something new.
    pub tabs: Vec<Tab>,
}

pub async fn check(scope: &Scope, check: Check) -> laravel::Result<Delta> {
    let at = now();
    let since = check.since.min(at);
    let seq = latest().await?;
    let oldest = edge(false).await?;
    let refresh = check.after > seq || (oldest > 0 && check.after + 1 < oldest);

    let shown: Vec<String> = check.shown.into_iter().take(MAX_SHOWN).collect();
    let still: HashMap<u64, Post> = Post::query()
        .filter(col("posts.public_id").is_in(shown.clone()) & window::readable(scope.viewer, at))
        .get()
        .await?
        .into_iter()
        .map(|post| (post.id, post.clone()))
        .collect();
    let readable: HashSet<&str> = still.values().map(|post| post.public_id.as_str()).collect();
    // Gone and never there read the same.
    let mut gone: Vec<String> = shown
        .iter()
        .filter(|id| !readable.contains(id.as_str()))
        .cloned()
        .collect();

    let mut revised = HashSet::new();
    let mut counted = HashSet::new();
    let changes = FeedChange::query()
        .filter(col("feed_changes.id").gt(check.after))
        .filter(col("feed_changes.post_id").is_in(still.keys().copied().collect::<Vec<_>>()))
        .get()
        .await?;
    for change in changes.iter() {
        match change.kind.as_str() {
            "counters" => counted.insert(change.post_id),
            _ => revised.insert(change.post_id),
        };
    }
    // A correction may bring in what the reader hides: the card goes, the new words with it.
    if let Some(verdicts) = &scope.verdicts {
        let rewritten: Vec<u64> = revised.iter().copied().collect();
        for post in verdicts.reasons(check.tab, &rewritten).await?.keys() {
            if revised.remove(post)
                && let Some(post) = still.get(post)
            {
                counted.remove(&post.id);
                gone.push(post.public_id.clone());
            }
        }
    }
    let patches = async |ids: Vec<u64>| -> laravel::Result<Vec<Patch>> {
        let mut patches = Vec::new();
        for post in ids.iter().filter_map(|id| still.get(id)) {
            if let Some(view) = view::view(post, Some(scope.viewer), None).await? {
                patches.push(Patch {
                    id: post.public_id.clone(),
                    post: view,
                });
            }
        }

        Ok(patches)
    };
    // A post whose words changed is offered whole; its counts come with it.
    let counted: Vec<u64> = counted.difference(&revised).copied().collect();
    let revised = patches(revised.into_iter().collect()).await?;
    let counters = patches(counted).await?;

    let (count, newest) = window::fresh(scope, check.tab, &check.filters, since, at, &shown).await?;
    let mut authors = Vec::new();
    for post in &newest {
        if authors.len() < AUTHORS && !authors.contains(&post.author_id) {
            authors.push(post.author_id);
        }
    }
    let authors = friends::summaries(scope.viewer, &authors).await?;
    let mut items = None;
    if check.reveal && count <= MAX_REVEALED {
        let previous = prefs::find(scope.viewer).await?.and_then(|row| row.previous_visit_at);
        let arrangement = Arrangement {
            previous_visit: previous,
        };
        items = Some(window::items(scope, check.tab, newest, arrangement, &check.filters).await?);
    }
    let mut tabs = Vec::new();
    for tab in Tab::EVERY {
        if tab != check.tab && scope.has_sources(tab).await? && window::has_new(scope, tab, since).await? {
            tabs.push(tab);
        }
    }

    Ok(Delta {
        seq,
        refresh,
        fresh: Fresh { count, authors },
        since: items.is_some().then(|| at.as_microsecond().to_string()),
        items,
        gone,
        revised,
        counters,
        tabs,
    })
}
