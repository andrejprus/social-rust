//! Taking in what a reader's screen reports. Only what the reader may read is taken, never the
//! author's own looks, and nothing of somebody who reads privately.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::{KINDS, SOURCES, jobs, rollup};
use crate::domain::feed::prefs;
use crate::domain::posts::{self, audience, share};
use crate::models::{CoauthorStatus, Follow, FollowStatus, Post, PostCoauthor, PostStage, ReadingSession, ViewEvent};

/// One view as a screen tells of it.
#[derive(Clone, Debug)]
pub struct Seen {
    pub id: String,
    pub post: String,
    pub kind: String,
    pub source: String,
    /// Came back after being scrolled away.
    pub again: bool,
    pub after_end: bool,
}

/// One view that passed, ready to be stored.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Counted {
    pub event_id: String,
    pub post_id: u64,
    pub reader_id: Option<u64>,
    pub kind: String,
    pub source: String,
    pub follower: bool,
    pub again: bool,
    pub after_end: bool,
    pub revision_id: Option<u64>,
    pub at: i64,
}

/// How far one visit has got, as its screen tells.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Progress {
    pub session: String,
    pub source: String,
    pub mode: String,
    pub active_ms: i64,
    pub blocks: i64,
    pub deepest: i64,
    pub middle: bool,
    pub finished: bool,
    pub jumped: bool,
    pub first_heading_ms: Option<i64>,
    /// Chapter number and how often it was gone back to.
    pub returns: Vec<(u32, u32)>,
}

/// The longest one visit can count, and the most blocks a post has.
const MOST_ACTIVE_MS: i64 = 4 * 60 * 60 * 1000;
const MOST_BLOCKS: i64 = 500;

fn well_formed(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

async fn private(viewer: Option<u64>) -> laravel::Result<bool> {
    Ok(match viewer {
        Some(viewer) => prefs::cached_settings(viewer).await?.history_private,
        None => false,
    })
}

/// The post behind `public_id`, if a look at it by this viewer counts.
async fn countable(
    viewer: Option<u64>,
    public_id: &str,
    source: &str,
    token: Option<&str>,
) -> laravel::Result<Option<Post>> {
    if !SOURCES.contains(&source) {
        return Ok(None);
    }
    let Some(post) = posts::find(public_id).await? else {
        return Ok(None);
    };
    if post.stage != PostStage::Published || viewer == Some(post.author_id) {
        return Ok(None);
    }
    if let Some(viewer) = viewer {
        let signs = PostCoauthor::query()
            .filter(PostCoauthor::post_id.eq(post.id))
            .filter(PostCoauthor::user_id.eq(viewer))
            .get()
            .await?
            .iter()
            .any(|coauthor| coauthor.status == CoauthorStatus::Approved);
        if signs {
            return Ok(None);
        }
    }
    let readable = match source {
        "link" => match token {
            Some(token) => share::opens(token, &post, viewer).await?,
            None => false,
        },
        "embed" => share::embeddable(&post).await?,
        _ => audience::can_read(&post, viewer).await?,
    };

    Ok(readable.then_some(post))
}

async fn follows(viewer: Option<u64>, author: u64) -> laravel::Result<bool> {
    let Some(viewer) = viewer else {
        return Ok(false);
    };

    Ok(Follow::query()
        .filter(Follow::follower_id.eq(viewer))
        .filter(Follow::followed_id.eq(author))
        .get()
        .await?
        .iter()
        .any(|follow| follow.status == FollowStatus::Active))
}

/// Checks a batch and queues what counts. What does not count is dropped without a word, so
/// that nobody learns which posts exist.
pub async fn views(viewer: Option<u64>, seen: Vec<Seen>, token: Option<String>) -> laravel::Result<()> {
    if private(viewer).await? {
        return Ok(());
    }
    let at = laravel::now().timestamp().as_second();
    let mut known: HashMap<(String, String), Option<(Post, bool)>> = HashMap::new();
    let mut counted = Vec::new();
    for one in seen {
        if !well_formed(&one.id) || !KINDS.contains(&one.kind.as_str()) {
            continue;
        }
        let key = (one.post.clone(), one.source.clone());
        if !known.contains_key(&key) {
            let post = countable(viewer, &one.post, &one.source, token.as_deref()).await?;
            let post = match post {
                Some(post) => {
                    let follower = follows(viewer, post.author_id).await?;
                    Some((post, follower))
                }
                None => None,
            };
            known.insert(key.clone(), post);
        }
        let Some((post, follower)) = &known[&key] else {
            continue;
        };
        counted.push(Counted {
            event_id: one.id,
            post_id: post.id,
            reader_id: viewer,
            kind: one.kind,
            source: one.source,
            follower: *follower,
            again: one.again,
            after_end: one.after_end,
            revision_id: post.current_revision_id,
            at,
        });
    }
    if !counted.is_empty() {
        jobs::StoreViews { views: counted }.dispatch().await?;
    }

    Ok(())
}

/// Checks one report of a visit and queues it.
pub async fn progress(
    viewer: Option<u64>,
    post: &str,
    mut progress: Progress,
    token: Option<String>,
) -> laravel::Result<()> {
    if private(viewer).await?
        || !well_formed(&progress.session)
        || !["page", "reader"].contains(&progress.mode.as_str())
    {
        return Ok(());
    }
    let Some(post) = countable(viewer, post, &progress.source, token.as_deref()).await? else {
        return Ok(());
    };
    progress.active_ms = progress.active_ms.clamp(0, MOST_ACTIVE_MS);
    progress.blocks = progress.blocks.clamp(0, MOST_BLOCKS);
    progress.deepest = progress.deepest.clamp(0, progress.blocks);
    progress.first_heading_ms = progress.first_heading_ms.map(|ms| ms.clamp(0, MOST_ACTIVE_MS));
    progress.returns.truncate(MOST_BLOCKS as usize);
    jobs::StoreReading {
        post_id: post.id,
        reader_id: viewer,
        progress,
        at: laravel::now().timestamp().as_second(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Stores views; one already stored is left as it is, so a job may run twice.
pub async fn store(views: Vec<Counted>) -> laravel::Result<()> {
    let mut touched = Vec::new();
    for view in views {
        if ViewEvent::first_where(ViewEvent::event_id.eq(&view.event_id))
            .await?
            .is_some()
        {
            continue;
        }
        let repeat = view.again
            || match view.reader_id {
                Some(reader) if view.kind != super::LINK => ViewEvent::query()
                    .filter(ViewEvent::reader_id.eq(Some(reader)))
                    .filter(ViewEvent::post_id.eq(view.post_id))
                    .filter(ViewEvent::kind.ne(super::LINK))
                    .first()
                    .await?
                    .is_some(),
                _ => false,
            };
        let at = laravel::time::Timestamp::from_second(view.at)?;
        let day = super::day_of(at);
        touched.push((view.post_id, day.clone()));
        laravel::model::create!(ViewEvent {
            event_id: view.event_id,
            post_id: view.post_id,
            reader_id: view.reader_id,
            kind: view.kind,
            source: view.source,
            follower: view.follower,
            repeat: repeat,
            after_end: view.after_end,
            revision_id: view.revision_id,
            day: day,
            occurred_at: at,
        })
        .await?;
    }
    rollup::soon(touched).await
}

/// Keeps the furthest a visit got. Reports may arrive twice or out of order.
pub async fn store_reading(post_id: u64, reader_id: Option<u64>, progress: Progress, at: i64) -> laravel::Result<()> {
    let found = ReadingSession::first_where(ReadingSession::session_id.eq(&progress.session)).await?;
    let mut returns: std::collections::BTreeMap<u32, u32> = found
        .as_ref()
        .and_then(|session| serde_json::from_str(&session.returns).ok())
        .unwrap_or_default();
    for (chapter, count) in &progress.returns {
        let kept = returns.entry(*chapter).or_default();
        *kept = (*kept).max((*count).min(100));
    }
    let returns = serde_json::to_string(&returns)?;
    let Some(mut session) = found else {
        let at = laravel::time::Timestamp::from_second(at)?;
        laravel::model::create!(ReadingSession {
            session_id: progress.session,
            post_id: post_id,
            reader_id: reader_id,
            day: super::day_of(at),
            source: progress.source,
            mode: progress.mode,
            active_ms: progress.active_ms,
            blocks: progress.blocks,
            deepest: progress.deepest,
            middle: progress.middle,
            finished: progress.finished,
            jumped: progress.jumped,
            first_heading_ms: progress.first_heading_ms,
            returns: returns,
        })
        .await?;
        return Ok(());
    };
    // Somebody else's visit under the same name is left alone.
    if session.post_id != post_id || session.reader_id != reader_id {
        return Ok(());
    }
    let first = match (session.first_heading_ms, progress.first_heading_ms) {
        (Some(old), Some(new)) => Some(old.min(new)),
        (old, new) => old.or(new),
    };
    laravel::model::update!(session {
        active_ms: session.active_ms.max(progress.active_ms),
        blocks: session.blocks.max(progress.blocks),
        deepest: session.deepest.max(progress.deepest),
        middle: session.middle || progress.middle,
        finished: session.finished || progress.finished,
        jumped: session.jumped || progress.jumped,
        first_heading_ms: first,
        returns: returns,
    })
    .await?;

    Ok(())
}
