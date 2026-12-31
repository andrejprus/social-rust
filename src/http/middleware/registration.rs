use laravel::auth::{Auth, TwoFactor};
use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::domain::registration;
use crate::models::User;

/// Registration is for guests. Whoever is already on their way in is sent to the step they are
/// at, a form left open in another tab included, so nothing is shown or created twice.
#[middleware]
pub async fn leave_registration(
    auth: Auth<User>,
    two_factor: TwoFactor<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await? {
        return Ok(Redirect::to(registration::destination(&user).await?.path()).into_response());
    }
    if two_factor.challenged_user().await?.is_some() {
        return Ok(Redirect::to("/two-factor-challenge").into_response());
    }

    Ok(next.run(request).await)
}
