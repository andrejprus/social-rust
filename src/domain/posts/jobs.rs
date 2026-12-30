//! Work of posts that runs on the queue.

use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::domain::feed::sync;
use crate::domain::shared;
use crate::events::PostPublished;
use crate::models::{Post, PostStage};

/// Tells that a post is out, once the time to take it back is over. Nothing is told of one
/// that was taken back meanwhile.
#[derive(Queueable)]
pub struct AnnouncePost {
    pub post_id: u64,
    pub published_at: Timestamp,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl AnnouncePost {
    async fn handle(self) -> laravel::Result<()> {
        let Some(post) = Post::find(self.post_id).await? else {
            return Ok(());
        };
        if post.stage != PostStage::Published || post.published_at != Some(self.published_at) {
            return Ok(());
        }
        // Asked for twice, told once.
        if sync::announced(post.id, self.published_at).await? {
            return Ok(());
        }
        super::mentions::signal(&post, None).await?;
        PostPublished { post_id: post.id }.dispatch().await
    }
}

/// Longer than one batch takes.
const BATCH_SECONDS: i64 = 600;

/// One batch of a change of older posts; it queues the next until none is left.
#[derive(Queueable)]
pub struct NarrowAudience {
    pub change_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl NarrowAudience {
    async fn handle(self) -> laravel::Result<()> {
        let change_id = self.change_id;
        // A batch asked for twice is worked once: the other run finds the lock taken.
        let more = shared::alone(&format!("narrow:{change_id}"), BATCH_SECONDS, || async move {
            super::bulk::work(change_id).await
        })
        .await?;
        if more == Some(true) {
            NarrowAudience { change_id }.dispatch().await?;
        }

        Ok(())
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        super::bulk::give_up(self.change_id).await
    }
}
