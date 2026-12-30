//! Reacting to a post or a reply, and the list of who did.

use laravel::lang;
use laravel::prelude::*;

use super::posts::invalid;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::feed::sync;
use crate::domain::reactions::{self, Summary, Target, people};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Choice {
    #[validate(required, max_length(40))]
    key: String,
    /// Whether the sign is to be there.
    #[serde(default)]
    on: bool,
}

#[laravel::query]
pub struct Who {
    key: Option<String>,
    q: Option<String>,
    from: Option<usize>,
}

async fn found(viewer: u64, kind: &str, key: &str) -> laravel::Result<Target> {
    match reactions::target(viewer, kind, key).await? {
        Some(target) => Ok(target),
        None => Err(laravel::abort(404)),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((kind, id)): Params<(String, String)>,
    Valid(form): Valid<Choice>,
) -> laravel::Result<Json<Summary>> {
    ensure_can_publish(&user)?;
    let target = found(user.id, &kind, &id).await?;
    let multiple = reactions::multiple(target.post.id).await?;
    if !reactions::apply(user.id, &target, &form.key, form.on, multiple).await? {
        return Err(invalid("key", lang::get!("reactions.unknown")));
    }
    // Open feeds recount the post.
    if target.kind == reactions::POST {
        sync::record(target.post.id, "counters").await?;
    }

    Ok(Json(reactions::summary_of(user.id, &target, multiple).await?))
}

pub async fn people(
    Authenticated(user): Authenticated<User>,
    Params((kind, id)): Params<(String, String)>,
    Query(who): Query<Who>,
) -> laravel::Result<Json<people::Listed>> {
    let target = found(user.id, &kind, &id).await?;
    let query: String = who.q.unwrap_or_default().chars().take(60).collect();
    let listed = people::page(
        user.id,
        &target,
        who.key.as_deref().filter(|key| !key.is_empty()),
        &query,
        who.from.unwrap_or_default(),
    )
    .await?;

    Ok(Json(listed))
}
