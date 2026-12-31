//! The rules of the portal, one module per subject. Handlers only call into these.

pub mod accounts;
pub mod background;
pub mod blocking;
pub mod circles;
pub mod comments;
pub mod credentials;
pub mod discovery;
pub mod email_verification;
pub mod feed;
pub mod follows;
pub mod friends;
pub mod handles;
pub mod insights;
pub mod invitations;
pub mod keyed;
pub mod legal;
pub mod login;
pub mod lost_jobs;
pub mod media;
pub mod names;
pub mod navigation;
pub mod notifications;
pub mod onboarding;
pub mod password_reset;
pub mod passwords;
pub mod posts;
pub mod presence;
pub mod privacy;
pub mod profiles;
pub mod reactions;
pub mod registration;
pub mod retention;
pub mod scroll;
pub mod security;
pub mod sessions;
pub mod shared;
pub mod starter_sets;

use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

/// The start of a calendar day, `days` later, in the reader's time zone, so that a filter
/// cuts days where the list shows them. UTC when no zone, or an unknown one, came with the
/// request. `None` for text that is not a date.
pub(crate) fn day_start(date: &str, days: i64, zone: &str) -> Option<Timestamp> {
    let date: Date = date.parse().ok()?;
    let date = date.checked_add(days.days()).ok()?;
    let zoned = date.in_tz(zone).or_else(|_| date.in_tz("UTC")).ok()?;

    Some(zoned.timestamp())
}
pub mod welcome;
