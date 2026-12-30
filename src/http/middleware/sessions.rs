use laravel::auth::Auth;
use laravel::http::{Method, Next, Request, Response, StatusCode, middleware};
use laravel::inertia;
use laravel::lang;
use laravel::prelude::*;

use crate::domain::login;
use crate::domain::notifications::push;
use crate::domain::sessions::{self, Origin, Reason};
use crate::http::handlers::auth;
use crate::models::User;

/// Where the session guard keeps who is signed in. Absent for a user that a test put there.
const SIGNED_IN_KEY: &str = "_auth.web";
/// The framework's remember cookie.
const REMEMBER_COOKIE: &str = "remember_web";

/// Ends the sessions that are over: those of frozen accounts, and those whose row was ended or
/// ran out, remembered ones included. Notes remembered sign-ins.
#[middleware]
pub async fn guard_sessions(guard: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let user = guard.user().await?;
    if user.is_none() && lost_session(&request) {
        // Not a redirect to the sign-in page: the client keeps the form and what was typed.
        return Ok((StatusCode::UNAUTHORIZED, [("x-session-expired", "1")]).into_response());
    }
    if let Some(user) = user {
        if let Some(until) = user.frozen() {
            sessions::end_current(user.id, request.session()?, Reason::Frozen).await?;
            if let Some(device) = request.cookie(login::DEVICE_COOKIE) {
                push::detach_device(user.id, &device).await?;
            }
            guard.logout_current_device().await?;

            return Ok(redirect!(auth::show_login)
                .with("status", login::frozen_message(until))
                .into_response());
        }
        let by_cookie = guard.via_remember().await?;
        if by_cookie {
            login::record_sign_in(&user).await?;
            let device = request.cookie(login::DEVICE_COOKIE);
            login::seen_again(&user, device, request.header("user-agent")).await?;
        }
        if !registered(&user, &request, by_cookie).await? {
            return sign_out(&guard, &user, &request).await;
        }
    }

    Ok(next.run(request).await)
}

/// Whether the session behind a signed-in request is still open.
async fn registered(user: &User, request: &Request, by_cookie: bool) -> laravel::Result<bool> {
    let session = request.session()?;
    if session.get::<serde_json::Value>(SIGNED_IN_KEY).is_none() {
        return Ok(true);
    }
    let remembered = by_cookie || request.cookie(REMEMBER_COOKIE).is_some();
    let id = match sessions::current_id(session) {
        Some(id) => id,
        None => {
            let device = request.cookie(login::DEVICE_COOKIE).unwrap_or_default();
            let origin = Origin {
                device: &device,
                user_agent: request.header("user-agent").unwrap_or_default(),
                ip: request.ip(),
                remembered,
            };
            let Some(id) = sessions::resume(user.id, &origin, by_cookie).await? else {
                return Ok(false);
            };
            session.put(sessions::KEY, &id);
            id
        }
    };

    Ok(sessions::enter(user.id, &id, remembered).await?.is_some())
}

async fn sign_out(guard: &Auth<User>, user: &User, request: &Request) -> laravel::Result<Response> {
    if let Some(device) = request.cookie(login::DEVICE_COOKIE) {
        push::detach_device(user.id, &device).await?;
    }
    guard.logout_current_device().await?;
    // What this session showed is not read back with the Back button.
    inertia::clear_history()?;
    // Signing in again leads back to the page asked for, if it was one.
    if asks_for_page(request) {
        request.session()?.put("url.intended", request.full_url());
    }
    if lost_session(request) {
        return Ok((StatusCode::UNAUTHORIZED, [("x-session-expired", "1")]).into_response());
    }

    Ok(redirect!(auth::show_login)
        .with("status", lang::get!("session.ended"))
        .with_header("Clear-Site-Data", "\"cache\"")
        .into_response())
}

fn asks_for_page(request: &Request) -> bool {
    *request.method() == Method::GET
        && request.header("x-background").is_none()
        && request.header("x-inertia-partial-data").is_none()
        && (request.header("x-inertia").is_some()
            || request
                .header("accept")
                .is_some_and(|accept| accept.contains("text/html")))
}

/// A request from a page of a signed-in account that says so: every change, and the reads that
/// add to the page on screen. Logging out again is left to run.
fn lost_session(request: &Request) -> bool {
    request.header("x-inertia").is_some() && request.header("x-signed-in").is_some() && request.path() != "/logout"
}
