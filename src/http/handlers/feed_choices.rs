//! What a reader decides about stacks of repeats. Every row belongs to the one asking.

use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::feed::merge;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Choice {
    kind: String,
    post: String,
    #[serde(default)]
    on: bool,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Choice>,
) -> laravel::Result<Json<Value>> {
    if !merge::choose(user.id, &form.kind, &form.post, form.on).await? {
        laravel::abort!(404);
    }

    Ok(Json(json!({ "ok": true })))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !merge::forget(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.feed_choice_removed")))
}
