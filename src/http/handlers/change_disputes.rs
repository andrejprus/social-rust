//! The link in the mail to a left address. Opening it changes nothing; sending its form does.

use laravel::auth::{Auth, Passwords};
use laravel::inertia::{self, Inertia, props};
use laravel::lang;
use laravel::prelude::*;

use crate::domain::credentials;
use crate::domain::password_reset;
use crate::domain::registration::mask_email;
use crate::http::middleware::leaving;
use crate::models::User;

pub async fn show(Params(id): Params<String>, request: Request) -> laravel::Result<Response> {
    // A link whose time is over names a change that can no longer be disputed either.
    let change = match request.validate_signature(&[]) {
        Ok(()) => credentials::disputable(&id).await?,
        Err(_) => None,
    };
    let url = match request.uri().query() {
        Some(query) => format!("{}?{query}", request.path()),
        None => request.path().to_owned(),
    };
    let page = inertia::render(
        "Auth/DisputeChange",
        props! {
            "newEmail" => change.map(|change| mask_email(&change.new_value)),
            "url" => url,
        },
    );

    Ok(page.into_response().with_header("referrer-policy", "no-referrer"))
}

pub async fn store(
    auth: Auth<User>,
    passwords: Passwords<User>,
    inertia: Inertia,
    session: Session,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(request.validate_signature(&[]).is_ok(), 403)?;
    let signed_in = auth.user().await?;

    let Some(user) = credentials::dispute(&id).await? else {
        return Ok(Redirect::back());
    };
    if signed_in.is_some_and(|signed_in| signed_in.id == user.id) {
        auth.logout_current_device().await?;
        leaving(&session);
        inertia.clear_history();
    }
    password_reset::send_now(&passwords, &user).await?;

    Ok(Redirect::back().with("status", lang::get!("credentials.disputed")))
}
