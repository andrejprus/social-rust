//! Work of posts that runs on the queue.

use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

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
        super::mentions::signal(&post, None).await?;
        PostPublished { post_id: post.id }.dispatch().await
    }
}

/// One batch of a change of older posts; it queues the next until none is left.
#[derive(Queueable)]
pub struct NarrowAudience {
    pub change_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl NarrowAudience {
    async fn handle(self) -> laravel::Result<()> {
        if super::bulk::work(self.change_id).await? {
            NarrowAudience {
                change_id: self.change_id,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        super::bulk::give_up(self.change_id).await
    }
}
