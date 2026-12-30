use laravel::auth::RequirePassword;
use laravel::http::{Next, Request, Response, middleware};
use laravel::time::ToSpan;

use crate::config::security::SecurityConfig;

/// Asks for the password again before a change that could take the account over or end it,
/// unless it was confirmed within `FRESH_AUTH_MINUTES`.
#[middleware]
pub async fn require_fresh_password(request: Request, next: Next) -> laravel::Result<Response> {
    let minutes = laravel::config().section::<SecurityConfig>().fresh_auth_minutes;
    let window = i64::try_from(minutes.clamp(1, 180)).unwrap_or(15);

    RequirePassword::within(window.minutes()).handle(request, next).await
}
