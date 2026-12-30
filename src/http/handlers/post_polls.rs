//! Voting on the polls of posts: a ballot cast, changed or taken back, and answers put
//! forward by voters.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::posts;
use crate::domain::posts::polls::{self, Added, Answer, Cast, Refusal, Removed, Voted};
use crate::models::{Post, User};

#[laravel::input]
pub struct Chosen {
    option: String,
    rank: Option<i64>,
    value: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Ballot {
    #[serde(default)]
    abstain: bool,
    #[serde(default)]
    answers: Vec<Chosen>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Addition {
    #[serde(default)]
    label: String,
}

async fn post(public_id: &str) -> laravel::Result<Post> {
    match posts::find(public_id).await? {
        Some(post) => Ok(post),
        None => laravel::abort!(404),
    }
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

fn answered(voted: Voted, status: String) -> laravel::Result<Redirect> {
    let message = match voted {
        Voted::Done => return Ok(Redirect::back().with("status", status)),
        Voted::NotFound => laravel::abort!(404),
        Voted::Closed => lang::get!("poll.closed_error"),
        Voted::Invalid(Refusal::Nothing) => lang::get!("poll.choose_something"),
        Voted::Invalid(Refusal::TooMany) => lang::get!("poll.too_many"),
        Voted::Invalid(Refusal::Unknown) => lang::get!("poll.unknown_answer"),
        Voted::Invalid(Refusal::Ranks) => lang::get!("poll.bad_ranks"),
        Voted::Invalid(Refusal::Scale) => lang::get!("poll.bad_step"),
    };

    Err(invalid("answers", message))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((id, key)): Params<(String, String)>,
    Valid(form): Valid<Ballot>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let cast = Cast {
        abstain: form.abstain,
        answers: form
            .answers
            .into_iter()
            .take(crate::domain::posts::content::MAX_OPTIONS + 1)
            .map(|chosen| Answer {
                option: chosen.option,
                rank: chosen.rank,
                value: chosen.value,
            })
            .collect(),
    };
    let voted = polls::vote(&post(&id).await?, &key, user.id, cast).await?;

    answered(voted, lang::get!("flash.vote_cast"))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((id, key)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let voted = polls::retract(&post(&id).await?, &key, user.id).await?;

    answered(voted, lang::get!("flash.vote_withdrawn"))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params((id, key)): Params<(String, String)>,
    Valid(form): Valid<Addition>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let message = match polls::add_option(&post(&id).await?, &key, user.id, &form.label).await? {
        Added::Done => return Ok(Redirect::back().with("status", lang::get!("flash.poll_option_added"))),
        Added::NotFound => laravel::abort!(404),
        Added::Closed => lang::get!("poll.closed_error"),
        Added::NotAllowed => lang::get!("poll.additions_off"),
        Added::Full => lang::get!("poll.full"),
        Added::Empty => lang::get!("poll.needs_label"),
    };

    Err(invalid("label", message))
}

/// The post's author takes away an answer somebody else put forward.
pub async fn destroy_option(
    Authenticated(user): Authenticated<User>,
    Params((id, key, option)): Params<(String, String, String)>,
) -> laravel::Result<Redirect> {
    match polls::remove_option(&post(&id).await?, &key, user.id, &option).await? {
        Removed::Done => Ok(Redirect::back().with("status", lang::get!("flash.poll_option_removed"))),
        Removed::NotFound => laravel::abort!(404),
    }
}
