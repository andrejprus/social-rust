//! Choosing and changing a handle, and the addresses that lead to a profile.

use laravel::auth::Auth;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::handles::{self, Dispute};
use crate::domain::profiles::{self, Seen};
use crate::domain::registration::VisibleText;
use crate::http::handlers::blocks;
use crate::models::User;

#[laravel::query]
pub struct Availability {
    #[serde(default)]
    handle: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateHandle {
    #[validate(required, label = "attribute.handle")]
    handle: String,
    #[serde(default)]
    redirect: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct FileDispute {
    #[validate(required, label = "attribute.handle")]
    handle: String,
    #[validate(required, max_length(100), VisibleText, label = "attribute.brand")]
    brand: String,
    #[validate(required, max_length(1000), VisibleText, label = "attribute.details")]
    details: String,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// Asked by the forms once typing pauses.
pub async fn availability(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<Availability>,
) -> laravel::Result<Json<Value>> {
    let answer = match handles::check(&query.handle, user.id).await? {
        Ok(handle) => json!({
            "available": true,
            "message": lang::get!("handle.available"),
            "url": handles::public_url(&handle.display),
        }),
        Err(rejection) => json!({
            "available": false,
            "message": rejection.message(),
            "url": null,
        }),
    };

    Ok(Json(answer))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdateHandle>,
) -> laravel::Result<Redirect> {
    if profiles::find(user.id).await?.is_none() {
        laravel::abort!(404);
    }
    if let Err(rejection) = handles::change(user.id, &form.handle, form.redirect).await? {
        return Err(invalid("handle", rejection.message()));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.handle_saved")))
}

pub async fn destroy_redirect(
    Authenticated(user): Authenticated<User>,
    Params(history): Params<u64>,
) -> laravel::Result<Redirect> {
    if !handles::cancel_redirect(user.id, history).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.redirect_cancelled")))
}

pub async fn store_dispute(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<FileDispute>,
) -> laravel::Result<Redirect> {
    let handle = handles::parse(&form.handle).map_err(|rejection| invalid("handle", rejection.message()))?;
    let status = match handles::dispute(user.id, &handle, &form.brand, &form.details).await? {
        Dispute::Filed => lang::get!("flash.dispute_filed"),
        Dispute::AlreadyFiled => lang::get!("flash.dispute_exists"),
        Dispute::NotTaken => return Err(invalid("handle", lang::get!("handle.not_taken"))),
    };

    Ok(Redirect::back().with("status", status))
}

/// `/profiles/{id}`: the address that keeps working after a change of handle. For somebody
/// the visitor blocked it answers itself, since redirecting would tell their present handle.
pub async fn permalink(auth: Auth<User>, Params(id): Params<u64>) -> laravel::Result<Response> {
    let visitor = auth.user().await?.map(|user| user.id);
    let Some(profile) = profiles::find(id).await? else {
        laravel::abort!(404);
    };
    let owner = User::find_or_fail(profile.user_id).await?;

    Ok(match profiles::seen_by(&owner, &profile, visitor).await? {
        Seen::Card(_) => Redirect::to(format!("/u/{}", profile.handle)).into_response(),
        Seen::Blocked { block_id, name } => blocks::stub(block_id, name).into_response(),
        Seen::Nothing => laravel::abort!(404),
    })
}

/// The old address of one's own card.
pub async fn own(Authenticated(user): Authenticated<User>) -> Redirect {
    Redirect::to(format!("/profiles/{}", user.id))
}

/// An old `/u/` address, forwarded only if its owner asked for that. A visitor who may not
/// see the card, on either side of a block, learns nothing, not even the handle.
pub async fn former_address(handle: &str, visitor: Option<u64>) -> laravel::Result<Redirect> {
    let Some(profile) = handles::redirect_target(handle).await? else {
        laravel::abort!(404);
    };
    let owner = User::find_or_fail(profile.user_id).await?;

    match profiles::seen_by(&owner, &profile, visitor).await? {
        Seen::Card(_) => Ok(Redirect::to(format!("/u/{}", profile.handle))),
        Seen::Blocked { .. } | Seen::Nothing => laravel::abort!(404),
    }
}
