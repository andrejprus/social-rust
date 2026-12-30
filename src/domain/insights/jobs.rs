//! Storing reports runs on the queue, so that a reader never waits for it.

use laravel::queue::{Queueable, job};

use super::ingest::{self, Counted, Progress};

#[derive(Queueable)]
pub struct StoreViews {
    pub views: Vec<Counted>,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl StoreViews {
    async fn handle(self) -> laravel::Result<()> {
        ingest::store(self.views).await
    }
}

#[derive(Queueable)]
pub struct StoreReading {
    pub post_id: u64,
    pub reader_id: Option<u64>,
    pub progress: Progress,
    pub at: i64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl StoreReading {
    async fn handle(self) -> laravel::Result<()> {
        ingest::store_reading(self.post_id, self.reader_id, self.progress, self.at).await
    }
}
