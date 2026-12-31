//! A request still under way when the session changes identity (signing in or out in another
//! tab, or a form sent twice) answers with the cookie of the session that is gone. Were the
//! browser to take it, it would undo the change.

use laravel::cache;
use laravel::http::header::SET_COOKIE;
use laravel::http::{Next, Request, Response, middleware};
use laravel::time::ToSpan;

use crate::domain::keyed;

/// Long enough for whatever was under way; short, so that a browser that never got the new
/// cookie is not left without one.
const UNDER_WAY_SECONDS: i64 = 30;
const XSRF_COOKIE: &str = "XSRF-TOKEN";

fn key_of(cookie: &str) -> laravel::Result<String> {
    Ok(format!(
        "session-replaced:{}",
        keyed::hex(&format!("session:{cookie}"))?
    ))
}

/// Says that this request is about to replace the browser's session, so that the answers of the
/// others still running with the old one set no cookie. It costs nothing if it does not happen.
pub async fn replacing(request: &Request) {
    let name = laravel::config().session.cookie.clone();
    let (Some(cookie), Some(id)) = (request.cookie(&name), request.id()) else {
        return;
    };
    let noted = match key_of(&cookie) {
        Ok(key) => cache::put(&key, id.to_owned(), UNDER_WAY_SECONDS.seconds()).await,
        Err(error) => Err(error),
    };
    if let Err(error) = noted {
        tracing::warn!(%error, "a session change was not noted");
    }
}

/// `replacing` for a sign-in, where only the first of the requests that share a session may
/// replace it: two tabs that send two accounts at once get one of them in. A store that cannot
/// be asked lets the sign-in go on.
pub async fn claim(request: &Request) -> bool {
    let name = laravel::config().session.cookie.clone();
    let (Some(cookie), Some(id)) = (request.cookie(&name), request.id()) else {
        return true;
    };
    let claimed = match key_of(&cookie) {
        Ok(key) => cache::add(&key, id.to_owned(), UNDER_WAY_SECONDS.seconds()).await,
        Err(error) => Err(error),
    };
    claimed.unwrap_or_else(|error| {
        tracing::warn!(%error, "a session change was not noted");
        true
    })
}

/// Gives back a claim that changed nothing.
pub async fn unclaim(request: &Request) {
    let name = laravel::config().session.cookie.clone();
    let (Some(cookie), Some(id)) = (request.cookie(&name), request.id()) else {
        return;
    };
    let Ok(key) = key_of(&cookie) else { return };
    // Only what this request took: another's claim stays.
    if cache::get::<String>(&key).await.ok().flatten().as_deref() == Some(id)
        && let Err(error) = cache::forget(&key).await
    {
        tracing::warn!(%error, "a session claim was not given back");
    }
}

/// Outside the session middleware, so that it sees the cookies that middleware sets.
#[middleware]
pub async fn keep_newer_cookie(request: Request, next: Next) -> laravel::Result<Response> {
    let name = laravel::config().session.cookie.clone();
    let sent = request.cookie(&name);
    let id = request.id().map(str::to_owned);
    let mut response = next.run(request).await;
    let Some(sent) = sent else {
        return Ok(response);
    };
    // A store that cannot be asked leaves the answer as it is.
    let replaced_by = match key_of(&sent) {
        Ok(key) => cache::get::<String>(&key).await.ok().flatten(),
        Err(_) => None,
    };
    if replaced_by.is_some_and(|by| Some(by) != id) {
        let kept: Vec<_> = response
            .headers()
            .get_all(SET_COOKIE)
            .iter()
            .filter(|cookie| {
                cookie.to_str().map_or(true, |cookie| {
                    let set = cookie.split('=').next().unwrap_or_default();
                    set != name && set != XSRF_COOKIE
                })
            })
            .cloned()
            .collect();
        response.headers_mut().remove(SET_COOKIE);
        for cookie in kept {
            response.headers_mut().append(SET_COOKIE, cookie);
        }
    }

    Ok(response)
}
