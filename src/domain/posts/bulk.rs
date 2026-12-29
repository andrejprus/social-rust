//! Narrowing who may read many older posts at once. It only ever narrows, touches nothing
//! published after it was asked for, and running a batch twice changes nothing more.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::audience::{self, Changed, Choice};
use super::jobs::NarrowAudience;
use crate::domain::day_start;
use crate::models::{Audience, BulkStatus, Post, PrivacyBulkChange};

const BATCH: u64 = 100;

/// What older posts can be narrowed to.
pub const TARGETS: [Audience; 2] = [Audience::Friends, Audience::OnlyMe];

/// The same audience brought down to `target`, or `None` if it is no wider already. A chosen
/// list may hold people who are not friends, so it is never turned into "friends".
fn narrower(current: Audience, target: Audience) -> Option<Audience> {
    match (target, current) {
        (Audience::Friends, Audience::Everyone | Audience::Members) => Some(Audience::Friends),
        (Audience::OnlyMe, current) if current != Audience::OnlyMe => Some(Audience::OnlyMe),
        _ => None,
    }
}

fn narrowed_columns(audience: &str, comment: &str, target: Audience) -> Option<(Audience, Audience)> {
    let audience = Audience::parse(audience).unwrap_or(Audience::OnlyMe);
    let comment = Audience::parse(comment).unwrap_or(Audience::OnlyMe);
    let (new, new_comment) = (narrower(audience, target), narrower(comment, target));
    if new.is_none() && new_comment.is_none() {
        return None;
    }

    Some((new.unwrap_or(audience), new_comment.unwrap_or(comment)))
}

/// The author's posts that were published before the moment and existed when asked.
fn older(author: u64, before: Timestamp, max_post: u64, after: u64) -> db::Condition {
    col("posts.author_id").eq(author)
        // Archived and deleted ones too, so that restoring one cannot bring its wide
        // audience back.
        & col("posts.published_at").is_not_null()
        & col("posts.published_at").lt(before)
        & col("posts.id").le(max_post)
        & col("posts.id").gt(after)
}

async fn newest_post(author: u64) -> laravel::Result<u64> {
    Ok(Post::query()
        .filter(Post::author_id.eq(author))
        .order_by(Post::id.desc())
        .first()
        .await?
        .map_or(0, |post| post.id))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// Published before the day.
    pub matched: i64,
    /// Of those, the ones that are wider than asked for.
    pub will_change: i64,
}

async fn count(author: u64, before: Timestamp, max_post: u64, target: Audience) -> laravel::Result<Preview> {
    let mut preview = Preview::default();
    let mut after = 0;
    loop {
        let posts = Post::query()
            .filter(older(author, before, max_post, after))
            .order_by(Post::id)
            .limit(BATCH)
            .get()
            .await?;
        let Some(last) = posts.last().map(|post| post.id) else {
            return Ok(preview);
        };
        for post in posts.iter() {
            preview.matched += 1;
            if narrowed_columns(&post.audience, &post.comment_audience, target).is_some() {
                preview.will_change += 1;
            }
        }
        after = last;
    }
}

/// The start of the day after the chosen one, in the author's zone.
pub fn until(day: &str, zone: &str) -> Option<Timestamp> {
    day_start(day, 1, zone)
}

/// What a change would do, without doing it.
pub async fn preview(author: u64, before: Timestamp, target: Audience) -> laravel::Result<Preview> {
    count(author, before, newest_post(author).await?, target).await
}

/// Queues the change. `None` while another of the author's is still working.
pub async fn start(author: u64, before: Timestamp, target: Audience) -> laravel::Result<Option<u64>> {
    db::transaction(async |_| {
        // One that has not moved for a day has lost its job, and does not hold up another.
        let stale = laravel::now().timestamp() - 24.hours();
        let busy = PrivacyBulkChange::query()
            .filter(PrivacyBulkChange::user_id.eq(author))
            .filter(col("privacy_bulk_changes.status").is_in(["queued", "running"]))
            .filter(col("privacy_bulk_changes.updated_at").gt(stale))
            .exists()
            .await?;
        if busy {
            return Ok(None);
        }
        let max_post = newest_post(author).await?;
        let found = count(author, before, max_post, target).await?;
        let change = create!(PrivacyBulkChange {
            user_id: author,
            audience: target.as_str(),
            before_at: before,
            max_post_id: max_post,
            matched: found.matched,
            status: BulkStatus::Queued,
        })
        .await?;
        NarrowAudience { change_id: change.id }.dispatch().await?;

        Ok(Some(change.id))
    })
    .await
}

/// One batch of a change. `true` if there is more to do.
pub async fn work(change_id: u64) -> laravel::Result<bool> {
    let Some(mut change) = PrivacyBulkChange::find(change_id).await? else {
        return Ok(false);
    };
    let Some(target) = Audience::parse(&change.audience).filter(|target| TARGETS.contains(target)) else {
        return Ok(false);
    };
    if matches!(change.status, BulkStatus::Done | BulkStatus::Failed) {
        return Ok(false);
    }
    let posts = Post::query()
        .filter(older(
            change.user_id,
            change.before_at,
            change.max_post_id,
            change.cursor,
        ))
        .order_by(Post::id)
        .limit(BATCH)
        .get()
        .await?;
    let mut changed = 0;
    for post in posts.iter() {
        let Some((audience, comment)) = narrowed_columns(&post.audience, &post.comment_audience, target) else {
            continue;
        };
        let choice = Choice {
            audience,
            comment,
            ..audience::stored(post).await?
        };
        // The same change as a single edit: traced, links closed, the event sent.
        let done = audience::change(change.user_id, &post.public_id, choice, true, None).await?;
        if done == Changed::Done {
            changed += 1;
        }
    }
    let (cursor, status) = match posts.last() {
        Some(last) if posts.len() as u64 == BATCH => (last.id, BulkStatus::Running),
        Some(last) => (last.id, BulkStatus::Done),
        None => (change.cursor, BulkStatus::Done),
    };
    let total = change.changed + changed;
    update!(change {
        cursor: cursor,
        changed: total,
        status: status,
    })
    .await?;

    Ok(status == BulkStatus::Running)
}

/// Marks a change whose job gave up, so that the author can ask again.
pub async fn give_up(change_id: u64) -> laravel::Result<()> {
    if let Some(mut change) = PrivacyBulkChange::find(change_id).await?
        && change.status != BulkStatus::Done
    {
        update!(change {
            status: BulkStatus::Failed,
        })
        .await?;
    }

    Ok(())
}

/// The last change of the author, to show how far it is.
pub async fn latest(author: u64) -> laravel::Result<Option<PrivacyBulkChange>> {
    PrivacyBulkChange::query()
        .filter(PrivacyBulkChange::user_id.eq(author))
        .order_by(PrivacyBulkChange::id.desc())
        .first()
        .await
}
