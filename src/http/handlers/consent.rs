use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::domain::legal;
use crate::domain::registration;
use crate::http::handlers::landing;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Consent {
    #[validate(accepted, label = "attribute.terms")]
    #[serde(default)]
    terms: bool,
    /// The revision that was on the screen.
    #[validate(required)]
    terms_version: String,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if !registration::terms_are_due(user.id).await? {
        return Ok(Redirect::to("/").into_response());
    }

    let version = legal::current(legal::TERMS).await?;

    Ok(inertia::render("Auth/Consent", props! { "version" => version }).into_response())
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form: Consent = request.validate().await?;
    if legal::current(legal::TERMS).await?.as_ref() != Some(&form.terms_version) {
        return Err(registration::stale_terms());
    }
    registration::accept_terms(user.id).await?;

    landing::destination(&user, &request).await
}
