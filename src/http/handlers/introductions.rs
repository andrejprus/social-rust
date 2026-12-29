//! Introducing two friends, and answering an introduction.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::friends::introductions::{self, Answered, Introduced};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreIntroduction {
    first: u64,
    second: u64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct AnswerIntroduction {
    agree: bool,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreIntroduction>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let refused = |message| Err(invalid("second", message));

    match introductions::introduce(user.id, form.first, form.second).await? {
        Introduced::Done => Ok(Redirect::back().with("status", lang::get!("flash.introduction_sent"))),
        Introduced::NotFriends => refused(lang::get!("friends.introduce_two_friends")),
        Introduced::AlreadyFriends => refused(lang::get!("friends.introduce_already")),
        Introduced::Unavailable => refused(lang::get!("friends.introduce_unavailable")),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<AnswerIntroduction>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;

    match introductions::answer(user.id, id, form.agree).await? {
        Answered::Done => Ok(Redirect::back().with("status", lang::get!("flash.introduction_answered"))),
        Answered::NotFound => laravel::abort!(404),
        Answered::Gone => Err(invalid("agree", lang::get!("friends.introduction_gone"))),
    }
}
