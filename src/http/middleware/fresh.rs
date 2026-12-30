use laravel::auth::RequirePassword;
use laravel::http::{Method, Next, Request, Response, middleware};
use laravel::time::ToSpan;

use crate::config::security::SecurityConfig;

/// Marks a session whose last change was not made because the password was asked for first.
pub const REPEAT: &str = "password.repeat";

/// Asks for the password again before a change that could take the account over or end it,
/// unless it was confirmed within `FRESH_AUTH_MINUTES`.
#[middleware]
pub async fn require_fresh_password(request: Request, next: Next) -> laravel::Result<Response> {
    let minutes = laravel::config().section::<SecurityConfig>().fresh_auth_minutes;
    let window = i64::try_from(minutes.clamp(1, 180)).unwrap_or(15);

    // A change that is sent away is not sent again by itself, which the owner is then told.
    let session = (*request.method() != Method::GET)
        .then(|| request.session().cloned())
        .transpose()?;
    let response = RequirePassword::within(window.minutes()).handle(request, next).await?;
    let asked = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|url| url.ends_with("/confirm-password"));
    if asked && let Some(session) = session {
        session.put(REPEAT, true);
    }

    Ok(response)
}
