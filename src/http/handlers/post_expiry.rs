//! When a post stops being shown.

use laravel::auth::Authenticated;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::Valid;

use super::post_schedule::chosen;
use super::posts::invalid;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::posts::expiry::{self, Ending};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct End {
    #[validate(required, max_length(10))]
    date: String,
    #[validate(required, max_length(5))]
    time: String,
    #[validate(required, max_length(64))]
    zone: String,
    #[validate(max_length(8))]
    fold: Option<String>,
    #[validate(max_length(64))]
    replacement: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<End>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let at = chosen(&form.date, &form.time, &form.zone, form.fold.as_deref())?;
    match expiry::set(user.id, &id, at, form.replacement.as_deref()).await? {
        Ending::Done => Ok(Redirect::back().with("status", lang::get!("flash.expiry_set"))),
        Ending::NotFound => laravel::abort!(404),
        Ending::Past => Err(invalid("time", lang::get!("schedule.past"))),
        Ending::BeforePublication => Err(invalid("time", lang::get!("expiry.before_publication"))),
        Ending::Replacement => Err(invalid("replacement", lang::get!("expiry.bad_replacement"))),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    if !expiry::cancel(user.id, &id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.expiry_cancelled")))
}
