//! What a reader has seen and read, and the history they can look through. Shown is not read:
//! a card is noted when it was on the screen, read when it stayed there or was opened, and
//! the reader may put it back among the unread. In private mode nothing is noted by itself.

use std::collections::HashMap;

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::{Tab, prefs, window};
use crate::domain::friends::PersonSummary;
use crate::domain::posts::{self, list, mentions, view};
use crate::models::{FeedPreference, FeedRead, FeedReadRange, Post, User};

/// The most ranges one feed keeps; the oldest give way.
const MAX_RANGES: usize = 100;
/// The entries of one page of the history.
const HISTORY_PAGE: usize = 20;
const HISTORY_BATCH: u64 = 50;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// What counts as read for one reader, beside the single marks.
#[derive(Debug, Default)]
pub struct Marks {
    pub viewer: u64,
    /// Everything out by then is read.
    boundary: Option<Timestamp>,
    ranges: Vec<(String, Timestamp, Timestamp)>,
}

impl Marks {
    pub async fn of(viewer: u64) -> laravel::Result<Self> {
        let boundary = prefs::find(viewer).await?.and_then(|row| row.read_before);
        let ranges = FeedReadRange::query()
            .filter(FeedReadRange::user_id.eq(viewer))
            .get()
            .await?
            .iter()
            .map(|row| (row.tab.clone(), row.from_at, row.to_at))
            .collect();

        Ok(Self {
            viewer,
            boundary,
            ranges,
        })
    }

    /// The ranges that hold in `tab`: its own, and those of the feed that holds everything.
    fn ranges(&self, tab: Tab) -> impl Iterator<Item = (Timestamp, Timestamp)> {
        self.ranges
            .iter()
            .filter(move |(of, ..)| of == tab.as_str() || of == Tab::All.as_str())
            .map(|(_, from, to)| (*from, *to))
    }

    /// The posts of `tab` the reader has not read. Their own are never among them.
    pub fn unread(&self, tab: Tab) -> Condition {
        let marked = |wanted: Condition| {
            col("posts.id").is_in(
                db::table("feed_reads")
                    .select(["post_id"])
                    .filter(col("feed_reads.user_id").eq(self.viewer) & wanted),
            )
        };
        let forced = marked(col("feed_reads.forced_unread").eq(true));
        let mut read = marked(col("feed_reads.read_at").is_not_null());
        if let Some(boundary) = self.boundary {
            read |= col("posts.published_at").le(boundary);
        }
        for (from, to) in self.ranges(tab) {
            read |= col("posts.published_at").ge(from) & col("posts.published_at").le(to);
        }

        col("posts.author_id").ne(self.viewer) & (forced | !read)
    }

    /// The same for one post, with its mark if there is one.
    pub fn is_unread(&self, tab: Tab, post: &Post, mark: Option<&FeedRead>) -> bool {
        if post.author_id == self.viewer {
            return false;
        }
        if mark.is_some_and(|mark| mark.forced_unread) {
            return true;
        }
        let covered = post.published_at.is_some_and(|at| {
            self.boundary.is_some_and(|boundary| at <= boundary)
                || self.ranges(tab).any(|(from, to)| from <= at && at <= to)
        });

        !(covered || mark.is_some_and(|mark| mark.read_at.is_some()))
    }
}

/// What a screen tells of the cards on it.
#[derive(Debug, Default)]
pub struct Report {
    /// Were on the screen.
    pub seen: Vec<String>,
    /// Stayed there long enough, or were opened.
    pub read: Vec<String>,
    /// The card at the top.
    pub position: Option<String>,
    /// The first and last of a stretch read through without a gap.
    pub range: Option<(String, String)>,
    /// The feed the stretch belongs to.
    pub tab: Option<Tab>,
    /// The time zone of the screen.
    pub zone: Option<String>,
}

async fn readable(viewer: u64, public_ids: Vec<String>) -> laravel::Result<Vec<Post>> {
    Ok(Post::query()
        .filter(col("posts.public_id").is_in(public_ids) & window::readable(viewer, now()))
        .get()
        .await?
        .into_iter()
        .collect())
}

async fn mark_of(user: u64, post: u64) -> laravel::Result<Option<FeedRead>> {
    FeedRead::first_where(FeedRead::user_id.eq(user) & FeedRead::post_id.eq(post)).await
}

/// The mark of a post, made where there is none. A card shown for the first time and the one
/// shown again keep the first time and move the latest.
async fn shown(user: u64, post: u64) -> laravel::Result<FeedRead> {
    let mut mark = FeedRead::first_or_create(
        FeedRead::user_id.eq(user) & FeedRead::post_id.eq(post),
        create!(FeedRead {
            user_id: user,
            post_id: post,
            seen_at: now(),
        }),
    )
    .await?;
    update!(mark {
        shown_at: Some(now()),
        in_history: true,
    })
    .await?;

    Ok(mark)
}

/// Notes what was on the screen. Posts the reader may not read are ignored; sent twice or
/// from two devices, it counts once, and a card put back among the unread stays there.
pub async fn report(user: u64, report: Report) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut row = prefs::row(user).await?;
        if let Some(zone) = report.zone.as_deref().filter(|zone| prefs::known_zone(zone))
            && row.zone != zone
        {
            update!(row { zone: zone.to_owned() }).await?;
        }
        if row.history_private {
            return Ok(());
        }
        let mut ids: Vec<String> = report.seen.iter().take(prefs::MAX_SEEN).cloned().collect();
        ids.extend(report.read.iter().take(prefs::MAX_SEEN).cloned());
        let found = readable(user, ids).await?;
        for post in &found {
            let mut mark = shown(user, post.id).await?;
            if report.read.contains(&post.public_id) && !mark.forced_unread && mark.read_at.is_none() {
                update!(mark { read_at: Some(now()) }).await?;
            }
        }
        if let (Some((first, last)), Some(tab)) = (&report.range, report.tab) {
            let ends = readable(user, vec![first.clone(), last.clone()]).await?;
            let times: Vec<Timestamp> = ends.iter().filter_map(|post| post.published_at).collect();
            if let (Some(from), Some(to)) = (times.iter().min(), times.iter().max()) {
                keep_range(user, tab, *from, *to).await?;
            }
        }
        // The card at the top was usually reported before: it is looked up on its own.
        if let Some(position) = report.position.clone()
            && let Some(post) = readable(user, vec![position]).await?.pop()
        {
            let tab = report.tab.unwrap_or_default().as_str();
            let mut places = prefs::places(&row);
            if places.insert(tab.to_owned(), post.id) != Some(post.id) || row.last_post_id != Some(post.id) {
                update!(row {
                    last_post_id: Some(post.id),
                    last_posts: serde_json::to_string(&places)?,
                })
                .await?;
            }
        }

        Ok(())
    })
    .await
}

/// Adds a stretch, joined with every one it overlaps.
async fn keep_range(user: u64, tab: Tab, mut from: Timestamp, mut to: Timestamp) -> laravel::Result<()> {
    let held = FeedReadRange::query()
        .filter(FeedReadRange::user_id.eq(user))
        .filter(col("feed_read_ranges.tab").eq(tab.as_str()))
        .order_by(FeedReadRange::to_at.desc())
        .get()
        .await?;
    let mut kept = 0;
    for range in held.into_iter() {
        if range.from_at <= to && from <= range.to_at {
            from = from.min(range.from_at);
            to = to.max(range.to_at);
            range.delete().await?;
            continue;
        }
        kept += 1;
        if kept >= MAX_RANGES {
            range.delete().await?;
        }
    }
    create!(FeedReadRange {
        user_id: user,
        tab: tab.as_str().to_owned(),
        from_at: from,
        to_at: to,
    })
    .await?;

    Ok(())
}

/// Marks one post read, or puts it back among the unread. `false` if the reader may not read
/// it. The later of two such wishes holds, from whichever device it came.
pub async fn mark(user: u64, public_id: &str, read: bool) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(post) = readable(user, vec![public_id.to_owned()]).await?.pop() else {
            return Ok(false);
        };
        let private = prefs::row(user).await?.history_private;
        let mut mark = match mark_of(user, post.id).await? {
            Some(mark) => mark,
            None => {
                let mut mark = shown(user, post.id).await?;
                if private {
                    update!(mark { in_history: false }).await?;
                }
                mark
            }
        };
        update!(mark {
            read_at: read.then(now),
            forced_unread: !read,
        })
        .await?;

        Ok(true)
    })
    .await
}

/// Marks everything that came out up to this post as read.
pub async fn mark_until(user: u64, public_id: &str) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(at) = readable(user, vec![public_id.to_owned()])
            .await?
            .pop()
            .and_then(|post| post.published_at)
        else {
            return Ok(false);
        };
        let mut row = prefs::row(user).await?;
        let boundary = row.read_before.map_or(at, |held| held.max(at));
        update!(row {
            read_before: Some(boundary)
        })
        .await?;
        // A later wish for everything takes over the single ones.
        update!(
            FeedRead::query()
                .filter(FeedRead::user_id.eq(user))
                .filter(col("feed_reads.forced_unread").eq(true))
                .filter(
                    col("feed_reads.post_id").is_in(
                        db::table("posts")
                            .select(["id"])
                            .filter(col("posts.published_at").le(at)),
                    ),
                ) {
                forced_unread: false,
            }
        )
        .await?;

        Ok(true)
    })
    .await
}

/// One post the reader had on their screen and may still read.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub excerpt: String,
    pub author: PersonSummary,
    pub shown_at: Timestamp,
    pub published_at: Option<Timestamp>,
}

/// Where the next page of the history starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct After {
    at: Timestamp,
    id: u64,
}

impl After {
    pub fn encode(&self) -> String {
        format!("{}.{}", self.at.as_microsecond(), self.id)
    }

    pub fn decode(value: &str) -> Option<Self> {
        let (at, id) = value.split_once('.')?;

        Some(Self {
            at: Timestamp::from_microsecond(at.parse().ok()?).ok()?,
            id: id.parse().ok()?,
        })
    }
}

/// The history, the latest first, narrowed to what `words` finds in the text or the name of
/// the author. A post the reader may not read any more is not in it.
pub async fn history(user: u64, words: &str, after: Option<After>) -> laravel::Result<(Vec<Entry>, Option<After>)> {
    let days = prefs::find(user).await?.map_or(90, |row| row.history_days);
    let words = words.trim().to_lowercase();
    let mut from = after;
    let mut entries = Vec::new();
    loop {
        let mut wanted = col("feed_reads.user_id").eq(user)
            & col("feed_reads.in_history").eq(true)
            & col("feed_reads.shown_at").is_not_null();
        if days > 0 {
            wanted &= col("feed_reads.shown_at").ge(now() - (days * 24).hours());
        }
        if let Some(After { at, id }) = from {
            wanted &=
                col("feed_reads.shown_at").lt(at) | (col("feed_reads.shown_at").eq(at) & col("feed_reads.id").lt(id));
        }
        let batch: Vec<FeedRead> = FeedRead::query()
            .filter(wanted)
            .order_by(FeedRead::shown_at.desc())
            .order_by(FeedRead::id.desc())
            .limit(HISTORY_BATCH)
            .get()
            .await?
            .into_iter()
            .collect();
        let found: HashMap<u64, Post> = Post::query()
            .filter(col("posts.id").is_in(batch.iter().map(|mark| mark.post_id).collect::<Vec<_>>()))
            .filter(window::readable(user, now()))
            .get()
            .await?
            .into_iter()
            .map(|post| (post.id, post.clone()))
            .collect();
        let names: HashMap<u64, String> = User::query()
            .filter(col("users.id").is_in(found.values().map(|post| post.author_id).collect::<Vec<_>>()))
            .get()
            .await?
            .iter()
            .map(|author| (author.id, author.name.to_lowercase()))
            .collect();
        for mark in &batch {
            let Some(shown_at) = mark.shown_at else { continue };
            from = Some(After {
                at: shown_at,
                id: mark.id,
            });
            let Some(post) = found.get(&mark.post_id) else {
                continue;
            };
            let text = mentions::words(post, user).await?;
            let matches = words.is_empty()
                || text.to_lowercase().contains(&words)
                || names.get(&post.author_id).is_some_and(|name| name.contains(&words));
            if !matches {
                continue;
            }
            let Some(view) = view::view(post, Some(user), None).await? else {
                continue;
            };
            entries.push(Entry {
                id: post.public_id.clone(),
                excerpt: list::excerpt(&text),
                author: view.author,
                shown_at,
                published_at: post.published_at,
            });
            if entries.len() == HISTORY_PAGE {
                return Ok((entries, from));
            }
        }
        if (batch.len() as u64) < HISTORY_BATCH {
            return Ok((entries, None));
        }
    }
}

/// Takes one post out of the history; it stays read. `false` if it is not in the reader's.
pub async fn forget(user: u64, public_id: &str) -> laravel::Result<bool> {
    let Some(post) = posts::find(public_id).await? else {
        return Ok(false);
    };
    let Some(mut mark) = mark_of(user, post.id).await? else {
        return Ok(false);
    };
    unlog(&mut mark).await?;

    Ok(true)
}

/// Takes a mark out of the history together with when the post was on the screen; that it was
/// read stays, without the moment.
async fn unlog(mark: &mut FeedRead) -> laravel::Result<()> {
    let read_at = mark.read_at.map(|_| Timestamp::UNIX_EPOCH);
    update!(mark {
        in_history: false,
        shown_at: None::<Timestamp>,
        seen_at: Timestamp::UNIX_EPOCH,
        created_at: Timestamp::UNIX_EPOCH,
        read_at: read_at,
    })
    .await?;

    Ok(())
}

/// Takes out of every history what is older than its reader keeps it.
pub async fn purge() -> laravel::Result<u64> {
    let kept = FeedPreference::query()
        .filter(col("feed_preferences.history_days").gt(0))
        .get()
        .await?;
    let mut removed = 0;
    for row in kept.into_iter() {
        let old = FeedRead::query()
            .filter(FeedRead::user_id.eq(row.user_id))
            .filter(col("feed_reads.in_history").eq(true))
            .filter(col("feed_reads.shown_at").lt(now() - (row.history_days * 24).hours()))
            .get()
            .await?;
        for mut mark in old.into_iter() {
            unlog(&mut mark).await?;
            removed += 1;
        }
    }

    Ok(removed)
}
