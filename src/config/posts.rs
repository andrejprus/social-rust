//! Limits of publishing.

pub struct PostsConfig {
    /// The most visible characters one post holds.
    pub max_chars: usize,
    pub max_images: usize,
    /// How long after publishing it can be taken back before others are told.
    pub undo_seconds: i64,
    /// The most posts pinned to one profile.
    pub max_pins: u64,
    /// How long a deleted post can be had back.
    pub trash_days: i64,
}
