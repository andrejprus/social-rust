//! The rules of the portal, one module per subject. Handlers only call into these.

pub mod accounts;
pub mod blocking;
pub mod email_verification;
pub mod friends;
pub mod handles;
pub mod login;
pub mod names;
pub mod navigation;
pub mod onboarding;
pub mod password_reset;
pub mod passwords;
pub mod privacy;
pub mod profiles;
pub mod registration;

use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

/// The start of a calendar day in UTC, `days` later; `None` for text that is not a date.
pub(crate) fn utc_day(date: &str, days: i64) -> Option<Timestamp> {
    let date: Date = date.parse().ok()?;

    Some(date.checked_add(days.days()).ok()?.in_tz("UTC").ok()?.timestamp())
}
