use laravel::http::{Next, Request, Response, middleware};
use laravel::prelude::*;

use crate::domain::legal;
use crate::domain::registration;
use crate::http::handlers::consent;
use crate::models::User;

/// Where the session keeps the version of the terms it has seen agreed to.
const AGREED: &str = "consent.terms";

/// Asks again for agreement when the terms have changed, before anything of the portal is used.
/// Signing out, the legal pages and deleting the account stay open.
#[middleware]
pub async fn require_current_terms(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let current = legal::current(legal::TERMS).await?.unwrap_or_default();
    let seen = format!("{}:{current}", user.id);
    if session.get::<String>(AGREED).as_deref() != Some(seen.as_str()) {
        if registration::terms_are_due(user.id).await? {
            // Where they were going, unless it was a read in the background.
            if request.method() == "GET" && !request.expects_json() {
                session.put("url.intended", request.full_url());
            }
            return Ok(redirect!(consent::show).into_response());
        }
        session.put(AGREED, seen);
    }

    Ok(next.run(request).await)
}
