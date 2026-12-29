//! Signing a post together: the author asks friends, they approve or decline.

use laravel::auth::Authenticated;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::Valid;

use super::posts::invalid;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::posts::coauthors::{self, Answered, Invited};
use crate::models::User;

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    Ok(inertia::render(
        "Posts/Coauthoring",
        props! { "shared" => coauthors::shared_with(user.id).await? },
    )
    .into_response()
    .with_header("cache-control", "private, no-store"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Invitation {
    user: u64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Invitation>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    match coauthors::invite(user.id, &id, form.user).await? {
        Invited::Done => Ok(Redirect::back().with("status", lang::get!("flash.coauthor_invited"))),
        Invited::NotFound => laravel::abort!(404),
        Invited::UnknownPerson => Err(invalid("user", lang::get!("coauthors.unknown"))),
        Invited::TooMany => Err(invalid("user", lang::get!("coauthors.too_many"))),
        Invited::Published => Err(invalid("user", lang::get!("posts.already_published"))),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((id, person)): Params<(String, u64)>,
) -> laravel::Result<Redirect> {
    if !coauthors::remove(user.id, &id, person).await? {
        laravel::abort!(404);
    }
    let message = lang::get!("flash.coauthor_removed");
    // Whoever takes themselves off may no longer be able to open the post.
    if person == user.id {
        return Ok(Redirect::to("/posts/coauthoring").with("status", message));
    }

    Ok(Redirect::back().with("status", message))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Approval {
    version: i64,
    /// What the approving page showed, link card included.
    mark: String,
}

async fn answered(user: &User, id: &str, version: i64, mark: &str, approve: bool) -> laravel::Result<Redirect> {
    match coauthors::answer(user.id, id, version, mark, approve).await? {
        Answered::Done if approve => Ok(Redirect::back().with("status", lang::get!("flash.coauthor_approved"))),
        Answered::Done => Ok(Redirect::to("/posts/coauthoring").with("status", lang::get!("flash.coauthor_declined"))),
        Answered::NotFound => laravel::abort!(404),
        Answered::Changed => Err(invalid("approval", lang::get!("coauthors.changed"))),
    }
}

pub async fn approve(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Approval>,
) -> laravel::Result<Redirect> {
    answered(&user, &id, form.version, &form.mark, true).await
}

pub async fn decline(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    answered(&user, &id, 0, "", false).await
}
