//! What a request does to what is shared between processes: it takes its turn, and it says what
//! it changed.

use laravel::auth::Auth;
use laravel::http::{Method, Next, Request, Response, middleware};

use crate::domain::shared::{self, Source};
use crate::models::User;

/// Longer than the slowest submission these routes take.
const SUBMIT_SECONDS: i64 = 30;

/// Sent often in the background, and changing nothing that is cached.
const PASSING: [&str; 3] = ["/feed/updates", "/feed/reads", "/posts/autosave"];

fn changes_something(request: &Request) -> bool {
    request.method() != Method::GET && request.method() != Method::HEAD && !request.is_precognitive()
}

/// After a signed-in account changes anything, what was cached of its own choices is read again,
/// whatever the outcome: a refused request may have changed a part.
#[middleware]
pub async fn refresh_own_choices(guard: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let passing = PASSING.iter().any(|path| request.path().starts_with(path));
    let user = match changes_something(&request) && !passing {
        true => guard.user().await?.map(|user| user.id),
        false => None,
    };
    let response = next.run(request).await;
    if let Some(user) = user {
        shared::changed(Source::Own(user)).await?;
    }

    Ok(response)
}

/// For the routes that change friendships, circles, follows or blocks: the counts of those lists
/// are read again, by everyone.
#[middleware]
pub async fn changes_relations(request: Request, next: Next) -> laravel::Result<Response> {
    let changes = changes_something(&request);
    let response = next.run(request).await;
    if changes {
        shared::changed(Source::Graph).await?;
    }

    Ok(response)
}

/// Two submissions of one account to one address run one after the other, so that the second
/// finds what the first stored.
#[middleware]
pub async fn one_at_a_time(guard: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let user = match changes_something(&request) {
        true => guard.user().await?.map(|user| user.id),
        false => None,
    };
    let Some(user) = user else {
        return Ok(next.run(request).await);
    };
    let name = format!("{user}:{}:{}", request.method(), request.path());

    shared::in_turn(&name, SUBMIT_SECONDS, || async move { Ok(next.run(request).await) }).await
}
