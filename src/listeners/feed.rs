//! The feed's log of changes. Written with the change itself, so that neither stands without
//! the other.

use laravel::event::{Event, listener};

use crate::domain::feed::sync;
use crate::events::{
    PostAudienceChanged, PostChanged, PostCountersChanged, PostPublished, PostSignersChanged, PostWithdrawn,
};

#[listener(at_dispatch)]
pub async fn note_published(event: Event<PostPublished>) -> laravel::Result<()> {
    sync::record(event.post_id, "published").await
}

#[listener(at_dispatch)]
pub async fn note_revised(event: Event<PostChanged>) -> laravel::Result<()> {
    sync::record(event.post_id, "revised").await
}

#[listener(at_dispatch)]
pub async fn note_signers(event: Event<PostSignersChanged>) -> laravel::Result<()> {
    sync::record(event.post_id, "revised").await
}

#[listener(at_dispatch)]
pub async fn note_counters(event: Event<PostCountersChanged>) -> laravel::Result<()> {
    sync::record(event.post_id, "counters").await
}

#[listener(at_dispatch)]
pub async fn note_audience(event: Event<PostAudienceChanged>) -> laravel::Result<()> {
    sync::record(event.post_id, "audience").await
}

#[listener(at_dispatch)]
pub async fn note_withdrawn(event: Event<PostWithdrawn>) -> laravel::Result<()> {
    sync::record(event.post_id, "withdrawn").await
}
