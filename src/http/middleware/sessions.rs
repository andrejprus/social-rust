use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, StatusCode, middleware};
use laravel::prelude::*;

use crate::domain::login;
use crate::domain::notifications::push;
use crate::http::handlers::auth;
use crate::models::User;

/// Ends the sessions of frozen accounts, remembered ones included, and notes remembered sign-ins.
#[middleware]
pub async fn guard_sessions(guard: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let user = guard.user().await?;
    if user.is_none() && lost_session(&request) {
        // Not a redirect to the sign-in page: the client keeps the form and what was typed.
        return Ok((StatusCode::UNAUTHORIZED, [("x-session-expired", "1")]).into_response());
    }
    if let Some(user) = user {
        if let Some(until) = user.frozen() {
            if let Some(device) = request.cookie(login::DEVICE_COOKIE) {
                push::detach_device(user.id, &device).await?;
            }
            guard.logout_current_device().await?;

            return Ok(redirect!(auth::show_login)
                .with("status", login::frozen_message(until))
                .into_response());
        }
        if guard.via_remember().await? {
            login::record_sign_in(&user).await?;
            let device = request.cookie(login::DEVICE_COOKIE);
            login::seen_again(&user, device, request.header("user-agent")).await?;
        }
    }

    Ok(next.run(request).await)
}

/// A request from a page of a signed-in account that says so: every change, and the reads that
/// add to the page on screen. Logging out again is left to run.
fn lost_session(request: &Request) -> bool {
    request.header("x-inertia").is_some() && request.header("x-signed-in").is_some() && request.path() != "/logout"
}
