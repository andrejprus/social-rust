//! Putting an event away until a day, or for an hour, and bringing it back.

use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::InvalidInput;

use crate::domain::day_start;
use crate::domain::notifications::{inbox, settings};
use crate::models::User;

/// The longest time in minutes, a week; longer is chosen as a day.
const MOST_MINUTES: i64 = 7 * 24 * 60;

#[laravel::input]
#[validate(authenticated)]
pub struct Postpone {
    minutes: Option<i64>,
    until: Option<Date>,
}

async fn put_away(user: u64, id: u64, until: Option<Timestamp>, done: String) -> laravel::Result<Redirect> {
    if !inbox::snooze(user, id, until).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", done))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Postpone>,
) -> laravel::Result<Redirect> {
    let now = laravel::now().timestamp();
    let until = match (form.minutes, form.until) {
        (Some(minutes), _) => (1..=MOST_MINUTES).contains(&minutes).then(|| now + minutes.minutes()),
        (None, Some(day)) => {
            let zone = settings::of(user.id).await?.timezone;
            day_start(&day.to_string(), 0, &zone).filter(|start| *start > now)
        }
        (None, None) => None,
    };
    let Some(until) = until else {
        let mut errors = InvalidInput::new();
        errors.add("until", lang::get!("notification.bad_date"));
        return Err(errors.into());
    };

    put_away(user.id, id, Some(until), lang::get!("notification.snoozed")).await
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    put_away(user.id, id, None, lang::get!("notification.returned")).await
}
