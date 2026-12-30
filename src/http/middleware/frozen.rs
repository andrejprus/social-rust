use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::lang;
use laravel::prelude::*;

use crate::domain::credentials;
use crate::models::User;

/// Refuses a change to how the account is entered while a dispute keeps it frozen.
#[middleware]
pub async fn require_open_credentials(guard: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if !request.is_precognitive()
        && let Some(user) = guard.user().await?
        && let Some(until) = credentials::frozen_until(&user)
    {
        let until = until.strftime("%Y-%m-%d %H:%M UTC").to_string();

        return Ok(Redirect::back()
            .with("status", lang::get!("credentials.frozen", until = until))
            .into_response());
    }

    Ok(next.run(request).await)
}
