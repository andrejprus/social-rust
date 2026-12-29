use laravel::http::{Next, Request, Response, middleware};

use crate::domain::navigation;

/// The pages of a switched off friends module do not exist.
#[middleware]
pub async fn require_friends_module(request: Request, next: Next) -> laravel::Result<Response> {
    if !navigation::enabled("friends") {
        laravel::abort!(404);
    }

    Ok(next.run(request).await)
}
