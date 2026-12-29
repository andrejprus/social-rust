//! What the author of a post decides about the replies under it: when they open and close,
//! who may write, one branch kept open, and whether several reactions may be given.

use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil;

use super::posts::invalid;
use crate::domain::comments;
use crate::domain::comments::controls::{self, Refused};
use crate::domain::posts::schedule::{self, Fold, Moment};
use crate::models::User;

/// Every field is left as it is when it is not sent; an empty date or note takes it off.
#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    opens_date: Option<String>,
    opens_time: Option<String>,
    closes_date: Option<String>,
    closes_time: Option<String>,
    /// Each moment carries the zone it was entered in.
    #[validate(max_length(64))]
    opens_zone: Option<String>,
    #[validate(max_length(64))]
    closes_zone: Option<String>,
    note: Option<String>,
    policy: Option<String>,
    /// Nought keeps no branch open.
    open_root: Option<u64>,
    multiple: Option<bool>,
}

/// The moment a day and a time of day stand for in the writer's zone.
fn moment(
    which: &str,
    date: &str,
    time: Option<&str>,
    zone: Option<&str>,
) -> laravel::Result<Option<laravel::time::Timestamp>> {
    let time = time.unwrap_or_default();
    if date.is_empty() && time.is_empty() {
        return Ok(None);
    }
    let wrong = || invalid(&format!("{which}_date"), lang::get!("comments.bad_moment"));
    let date: civil::Date = date.parse().map_err(|_| wrong())?;
    let time: civil::Time = time.parse().map_err(|_| wrong())?;

    match schedule::moment(date, time, zone.unwrap_or("UTC"), Some(Fold::Earlier)) {
        Moment::At(at) => Ok(Some(at)),
        Moment::UnknownZone => Err(invalid(&format!("{which}_zone"), lang::get!("comments.bad_moment"))),
        Moment::Twice(..) | Moment::Never => Err(wrong()),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
    Valid(form): Valid<Change>,
) -> laravel::Result<Redirect> {
    let Some(access) = comments::access(user.id, &post).await? else {
        laravel::abort!(404);
    };
    laravel::abort_unless(access.post.author_id == user.id, 403)?;
    let mut wanted = controls::settings(access.post.id).await?;
    if let Some(date) = &form.opens_date {
        wanted.opens_at = moment("opens", date, form.opens_time.as_deref(), form.opens_zone.as_deref())?;
    }
    if let Some(date) = &form.closes_date {
        wanted.closes_at = moment("closes", date, form.closes_time.as_deref(), form.closes_zone.as_deref())?;
    }
    if let Some(note) = &form.note {
        wanted.note = Some(note.clone());
    }
    if let Some(policy) = &form.policy {
        wanted.policy.clone_from(policy);
    }
    if let Some(root) = form.open_root {
        wanted.open_root = (root != 0).then_some(root);
    }
    if let Some(multiple) = form.multiple {
        wanted.multiple = multiple;
    }
    match controls::save(&access, wanted).await? {
        Ok(()) => Ok(Redirect::back().with("status", lang::get!("comments.settings_saved"))),
        Err(Refused::Order) => Err(invalid("closes_date", lang::get!("comments.closes_before_opens"))),
        Err(Refused::Note) => Err(invalid("note", lang::get!("comments.note_too_long"))),
        Err(Refused::Policy) => Err(invalid("policy", lang::get!("comments.unknown_policy"))),
        Err(Refused::Branch) => Err(invalid("open_root", lang::get!("comments.unknown_branch"))),
    }
}
