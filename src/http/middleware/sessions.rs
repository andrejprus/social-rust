use laravel::auth::Auth;
use laravel::http::{Method, Next, Request, Response, StatusCode, middleware};
use laravel::inertia;
use laravel::lang;
use laravel::prelude::*;

use crate::domain::login;
use crate::domain::notifications::push;
use crate::domain::sessions::{self, Entry, Origin, Reason};
use crate::http::handlers::auth;
use crate::models::User;

/// Where the session guard keeps who is signed in. Absent for a user that a test put there.
const SIGNED_IN_KEY: &str = "_auth.web";
/// The framework's remember cookie.
const REMEMBER_COOKIE: &str = "remember_web";
/// Where a session over the limit chooses which older one it replaces.
const LIMIT_PAGE: &str = "/settings/sessions/limit";
/// The offer to renew a password hash, which leads on to the page asked for by itself.
const RENEWAL_PAGE: &str = "/settings/password/renewal";
/// All that such a session reaches until it has chosen.
const BEFORE_CHOOSING: [&str; 5] = [LIMIT_PAGE, "/logout", "/confirm-password", "/terms", "/privacy"];

/// Flashed by a sign-out that answers with a redirect.
const LEAVING_KEY: &str = "leaving";

/// Says that the request now being answered signed its account out itself. The browser follows
/// the redirect with the headers of the page it left, which is not a session lost.
pub fn leaving(session: &Session) {
    session.flash(LEAVING_KEY, true);
}

/// Ends the sessions that are over: those of frozen accounts, and those whose row was ended or
/// ran out, remembered ones included. Notes remembered sign-ins.
#[middleware]
pub async fn guard_sessions(guard: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let user = guard.user().await?;
    if user.is_none() && lost_session(&request) && !request.session()?.has(LEAVING_KEY) {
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
            leaving(request.session()?);

            return Ok(redirect!(auth::show_login)
                .with("status", login::frozen_message(until))
                .into_response());
        }
        let by_cookie = guard.via_remember().await?;
        // A cookie restore may have happened before this request, or ahead of this guard: a
        // visit with outdated assets is turned around once the cookie has already been read.
        let restored = by_cookie || sessions::current_id(request.session()?).is_none();
        let entry = registered(&user, &request, by_cookie).await?;
        // A cookie that was refused signed nobody in.
        if restored && matches!(entry, Some(Entry::Open(_))) {
            login::record_sign_in(&user).await?;
            let device = request.cookie(login::DEVICE_COOKIE);
            login::seen_again(&user, device, request.header("user-agent")).await?;
        }
        // The link of a letter is for signed in and guests alike, and is never stored: it goes on
        // as a guest's where the session is over.
        let link = login::is_entry_link(request.path());
        match entry {
            Some(Entry::Open(row)) if row.pending && !link && !BEFORE_CHOOSING.contains(&request.path()) => {
                // Recording the offer would put it in place of the page the person was heading to.
                if asks_for_page(&request) && request.path() != RENEWAL_PAGE {
                    request.session()?.put("url.intended", request.full_url());
                }

                return Ok(Redirect::to(LIMIT_PAGE).into_response());
            }
            Some(Entry::Open(row)) => inertia::share("session", sessions::deadlines(&row))?,
            Some(Entry::Ended | Entry::Lapsed) if link => {
                end_here(&guard, &user, &request).await?;

                return Ok(next.run(request).await);
            }
            Some(Entry::Ended) => return sign_out(&guard, &user, &request, true).await,
            Some(Entry::Lapsed) => return sign_out(&guard, &user, &request, false).await,
            None => {}
        }
        let wants_private = request.header("x-inertia").is_some() || asks_for_page(&request);
        let mut response = next.run(request).await;
        // Kept by no browser or proxy, so that Back after signing out asks again.
        let kept_already = response
            .headers()
            .get("cache-control")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("no-store"));
        if wants_private && !kept_already {
            response = response.with_header("Cache-Control", "no-store, private");
        }

        return Ok(response);
    }

    Ok(next.run(request).await)
}

/// What the row of a signed-in request's session says. `None` for a user that no session holds.
async fn registered(user: &User, request: &Request, by_cookie: bool) -> laravel::Result<Option<Entry>> {
    let session = request.session()?;
    if session.get::<serde_json::Value>(SIGNED_IN_KEY).is_none() {
        return Ok(None);
    }
    let remembered = by_cookie || request.cookie(REMEMBER_COOKIE).is_some();
    let id = match sessions::current_id(session) {
        Some(id) => id,
        None => {
            // A sign-in by password or code is stored before anyone is signed in, so a session
            // without a row can only have come by remember cookie, and is held to its rules.
            if !by_cookie && (!remembered || session.has(sessions::UNFINISHED)) {
                return Ok(Some(Entry::Ended));
            }
            session.forget(sessions::UNFINISHED);
            let device = request.cookie(login::DEVICE_COOKIE).unwrap_or_default();
            let origin = Origin {
                device: &device,
                user_agent: request.header("user-agent").unwrap_or_default(),
                ip: request.ip(),
                remembered,
            };
            let Some(id) = sessions::resume(user, &origin).await? else {
                return Ok(Some(Entry::Ended));
            };
            session.put(sessions::KEY, &id);
            id
        }
    };

    sessions::enter(user, &id, remembered).await.map(Some)
}

/// Signs this browser out of a session that is over.
async fn end_here(guard: &Auth<User>, user: &User, request: &Request) -> laravel::Result<()> {
    if let Some(device) = request.cookie(login::DEVICE_COOKIE) {
        push::detach_device(user.id, &device).await?;
    }
    guard.logout_current_device().await?;
    // What this session showed is not read back with the Back button.
    inertia::clear_history()?;

    Ok(())
}

/// `ended` where somebody ended the session, which the other tabs of the browser are told.
async fn sign_out(guard: &Auth<User>, user: &User, request: &Request, ended: bool) -> laravel::Result<Response> {
    end_here(guard, user, request).await?;
    if ended {
        request.session()?.flash("signed_out", true);
    }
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
