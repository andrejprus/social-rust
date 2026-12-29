//! Keeping particular people out of a part of one's profile.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::privacy::center::{self, Exclusion, Outcome};
use crate::domain::privacy::profile::ProfilePart;
use crate::http::handlers::privacy::widening_error;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreException {
    #[validate(required, max_length(100), label = "attribute.handle")]
    handle: String,
    part: ProfilePart,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DestroyException {
    #[serde(default)]
    confirm_widening: bool,
}

fn handle_error(message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("handle", message);
    errors.into()
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreException>,
) -> laravel::Result<Redirect> {
    match center::exclude(user.id, &form.handle, form.part).await? {
        Exclusion::Done => Ok(Redirect::back().with("status", lang::get!("flash.exception_added"))),
        Exclusion::UnknownHandle => Err(handle_error(lang::get!("privacy.unknown_handle"))),
        Exclusion::Yourself => Err(handle_error(lang::get!("privacy.own_handle"))),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<DestroyException>,
) -> laravel::Result<Redirect> {
    match center::remove_exception(user.id, id, form.confirm_widening).await? {
        Outcome::Done => Ok(Redirect::back().with("status", lang::get!("flash.exception_removed"))),
        Outcome::NotFound => laravel::abort!(404),
        Outcome::Widens(widening) => Err(widening_error(center::describe(&widening))),
    }
}
