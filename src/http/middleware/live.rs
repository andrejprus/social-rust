//! Limits for live field checks, which arrive as a person types. They are counted apart from
//! the submissions, so checking a form never uses up the attempts to send it.

use laravel::http::middleware::Throttle;
use laravel::http::{Next, Request, Response, middleware};

/// Live checks a client may ask for in a minute.
const LIVE_PER_MINUTE: u32 = 60;

#[middleware]
pub async fn throttle_live_checks(request: Request, next: Next) -> laravel::Result<Response> {
    if !request.is_precognitive() {
        return Ok(next.run(request).await);
    }

    Throttle::per_minute(LIVE_PER_MINUTE)
        .bucket("live-checks")
        .handle(request, next)
        .await
}

/// The sign-up form: few accounts from one address, many checks while filling it in.
#[middleware]
pub async fn throttle_registration(request: Request, next: Next) -> laravel::Result<Response> {
    let limit = if request.is_precognitive() {
        Throttle::per_minute(LIVE_PER_MINUTE).bucket("register-live")
    } else {
        Throttle::per_minute(10).bucket("register")
    };

    limit.handle(request, next).await
}

/// Credential forms: checking a new value as it is typed does not use up the attempts to send it.
/// Starting a change and everything that mails or checks a code share the other allowance.
#[middleware]
pub async fn throttle_credentials(request: Request, next: Next) -> laravel::Result<Response> {
    let limit = if request.is_precognitive() {
        Throttle::per_minute(LIVE_PER_MINUTE).bucket("live-checks")
    } else {
        Throttle::per_minute(6).bucket("email-change")
    };

    limit.handle(request, next).await
}
