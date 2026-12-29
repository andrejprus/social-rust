use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::domain::login;
use crate::http::handlers::auth;
use crate::models::User;

/// Ends the sessions of frozen accounts, remembered ones included, and notes remembered sign-ins.
#[middleware]
pub async fn guard_sessions(guard: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = guard.user().await? {
        if let Some(until) = user.frozen_until.filter(|_| user.is_frozen()) {
            guard.logout_current_device().await?;

            return Ok(redirect!(auth::show_login)
                .with("status", login::frozen_message(until))
                .into_response());
        }
        if guard.via_remember().await? {
            login::record_sign_in(&user).await?;
        }
    }

    Ok(next.run(request).await)
}
