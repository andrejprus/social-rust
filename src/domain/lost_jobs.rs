//! Jobs are pushed to Redis after the commit that asks for them, so a crash or an outage between
//! the two loses the job while SQLite keeps what it was for. These look for such work and ask for
//! it again. Each job does its work once, however often it is asked for.

use laravel::db::{self, col};
use laravel::model::update;
use laravel::time::{Timestamp, ToSpan};

use crate::config::posts::PostsConfig;
use crate::domain::email_verification;
use crate::domain::posts::jobs::{AnnouncePost, NarrowAudience};
use crate::models::{Post, PrivacyBulkChange};

/// A job that has not done its work after this long is taken to be lost.
pub const LOST_AFTER_MINUTES: i64 = 10;
/// Older work is left alone: its author has been told, or has asked again.
const LOOKS_BACK_HOURS: i64 = 24;
const BATCH: u64 = 100;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// Changes of older posts whose next batch never came.
async fn narrowing() -> laravel::Result<u64> {
    let waiting = PrivacyBulkChange::query()
        .filter(col("privacy_bulk_changes.status").is_in(["queued", "running"]))
        .filter(col("privacy_bulk_changes.updated_at").lt(now() - LOST_AFTER_MINUTES.minutes()))
        .filter(col("privacy_bulk_changes.updated_at").gt(now() - LOOKS_BACK_HOURS.hours()))
        .limit(BATCH)
        .get()
        .await?;
    let mut asked = 0;
    for change in waiting.into_iter() {
        update!(
            PrivacyBulkChange::query().filter(PrivacyBulkChange::id.eq(change.id)) {
                updated_at: now(),
            }
        )
        .await?;
        NarrowAudience { change_id: change.id }.dispatch().await?;
        asked += 1;
    }

    Ok(asked)
}

/// Published posts that were never announced: the feed's log has no line for them.
async fn announcements() -> laravel::Result<u64> {
    let undo = laravel::config().section::<PostsConfig>().undo_seconds;
    let late = now() - undo.seconds() - LOST_AFTER_MINUTES.minutes();
    let silent = Post::query()
        .filter(col("posts.stage").eq("published"))
        .filter(col("posts.published_at").lt(late))
        .filter(col("posts.published_at").gt(now() - LOOKS_BACK_HOURS.hours()))
        .filter(
            !col("posts.id").is_in(
                db::table("feed_changes")
                    .select(["post_id"])
                    .filter(col("feed_changes.kind").eq("published")),
            ),
        )
        .limit(BATCH)
        .get()
        .await?;
    let mut asked = 0;
    for post in silent.into_iter() {
        let Some(published_at) = post.published_at else {
            continue;
        };
        AnnouncePost {
            post_id: post.id,
            published_at,
        }
        .dispatch()
        .await?;
        asked += 1;
    }

    Ok(asked)
}

/// How many jobs were asked for again.
pub async fn ask_again() -> laravel::Result<u64> {
    Ok(narrowing().await?
        + announcements().await?
        + email_verification::send_undelivered().await?
        + email_verification::publish_events(None).await?)
}
