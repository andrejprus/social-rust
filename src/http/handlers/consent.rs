use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::domain::login as sign_in;
use crate::domain::registration;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Consent {
    #[validate(accepted, label = "attribute.terms")]
    #[serde(default)]
    terms: bool,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if !registration::terms_are_due(user.id).await? {
        return Ok(Redirect::to("/").into_response());
    }

    Ok(inertia::render("Auth/Consent", props! {}).into_response())
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let _: Consent = request.validate().await?;
    registration::accept_terms(user.id).await?;

    sign_in::destination(&user, &request).await
}
