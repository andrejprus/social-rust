use laravel::http::{Next, Redirect, Request, Response, middleware};
use laravel::prelude::*;

use crate::domain::profiles;
use crate::models::User;

/// Sends an account without a finished questionnaire to it.
#[middleware]
pub async fn require_onboarded(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if profiles::find(user.id).await?.is_none() {
        return Ok(Redirect::to("/onboarding").into_response());
    }

    Ok(next.run(request).await)
}
