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
    /// Scheduled posts closer together than this are warned about.
    pub neighbour_minutes: i64,
    /// A scheduled post this late is not sent out any more.
    pub skip_after_hours: i64,
    /// The most people who sign one post with its author.
    pub max_coauthors: u64,
    /// How long before a post ends its author is told.
    pub expiry_warning_hours: i64,
    /// Whether pages are asked to describe the addresses posts name. Off unless switched on.
    pub link_previews: bool,
}
