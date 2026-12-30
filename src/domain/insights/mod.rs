//! What authors learn about their posts: views and reading, reported by the readers' screens,
//! worked into numbers that never name a reader.

pub mod filters;
pub mod ingest;
pub mod jobs;
pub mod reach;
pub mod reading;
pub mod rollup;

use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

/// A group of fewer readers than this is not shown.
pub const MIN_SEGMENT: u64 = 5;
/// How long views and visits are kept; the daily numbers stay.
pub const KEEP_DAYS: i64 = 400;
/// A view in a list; `OPEN` is the whole post opened, `LINK` a link pressed in it.
pub const VIEW: &str = "view";
pub const OPEN: &str = "open";
pub const LINK: &str = "link";
pub const KINDS: [&str; 3] = [VIEW, OPEN, LINK];
/// Where a post was met. `link` is a temporary link of its author.
pub const SOURCES: [&str; 10] = [
    "feed",
    "topic",
    "wall",
    "direct",
    "link",
    "embed",
    "notification",
    "search",
    "external",
    "reader",
];
/// The source of the daily row that counts everything.
pub const ALL: &str = "all";

/// The calendar day of a moment, in UTC, as it is stored.
pub fn day_of(at: Timestamp) -> String {
    date_of(at).to_string()
}

pub fn date_of(at: Timestamp) -> Date {
    at.in_tz("UTC").expect("UTC is a known zone").date()
}

pub fn today() -> Date {
    date_of(laravel::now().timestamp())
}

pub fn days_before(date: Date, days: i64) -> Date {
    date.checked_sub(days.days()).unwrap_or(date)
}

/// A group small enough to point at somebody.
pub fn small(count: u64) -> bool {
    count > 0 && count < MIN_SEGMENT
}

/// Hides the small parts of one whole. Where only one part would be hidden, the whole less the
/// others would give it away, so the next smallest goes with it.
pub fn suppress(parts: &[u64]) -> Vec<Option<u64>> {
    let mut shown: Vec<Option<u64>> = parts.iter().map(|&count| (!small(count)).then_some(count)).collect();
    if shown.iter().filter(|part| part.is_none()).count() == 1
        && let Some(next) = (0..parts.len())
            .filter(|&at| shown[at].is_some())
            .min_by_key(|&at| parts[at])
    {
        shown[next] = None;
    }

    shown
}
