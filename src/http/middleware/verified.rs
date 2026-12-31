use laravel::auth::RequireVerifiedEmail;
use laravel::http::{Next, Request, Response, StatusCode, middleware};
use laravel::lang;
use laravel::prelude::*;

use crate::models::User;

/// The stable reason given to a client that reads JSON; its wording follows the language.
pub const UNVERIFIED: &str = "email_verification_required";

/// Lets in only an account whose address is confirmed. A page is led to the waiting screen; a
/// request for data is told why in a form a program can act on.
#[middleware]
pub async fn require_verified_email(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let program = request.header("x-inertia").is_none() && request.expects_json();
    if program && user.email_verified_at.is_none() {
        let body = serde_json::json!({
            "code": UNVERIFIED,
            "message": lang::get!("verify.locked"),
        });

        return Ok((StatusCode::FORBIDDEN, Json(body)).into_response());
    }

    RequireVerifiedEmail.handle(request, next).await
}
