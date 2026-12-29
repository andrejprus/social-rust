//! Asking the writers of a branch whether it may become a post, and their answers.

use laravel::lang;
use laravel::prelude::*;

use super::posts::invalid;
use crate::domain::comments;
use crate::domain::comments::promotion::{self, Refused};
use crate::domain::email_verification::ensure_can_publish;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Answer {
    #[validate(required)]
    accept: bool,
}

fn answered(outcome: Result<(), Refused>) -> laravel::Result<Redirect> {
    match outcome {
        Ok(()) => Ok(Redirect::back()),
        Err(Refused::Forbidden) => Err(laravel::abort(403)),
        Err(Refused::Gone) => Err(laravel::abort(404)),
        Err(Refused::TooLong) => Err(invalid("comment", lang::get!("comments.branch_too_long"))),
        Err(Refused::Changed) => Err(invalid("accept", lang::get!("comments.branch_changed"))),
    }
}

pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let Some((access, root)) = comments::find(user.id, id).await? else {
        laravel::abort!(404);
    };
    answered(promotion::ask(&access, root.id).await?)
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Answer>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    answered(promotion::answer(user.id, id, form.accept).await?)
}
