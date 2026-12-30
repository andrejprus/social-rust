//! What one of the reader's sets is made of: its sources and conditions, and trying them on a
//! post.

use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use super::feed::rules_apply;
use super::feed_sets::{found, invalid, refused};
use crate::domain::feed::sets;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Source {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    private: bool,
}

pub async fn store_source(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Source>,
) -> laravel::Result<Redirect> {
    let Some(done) = sets::add_source(user.id, id, &form.kind, &form.key, form.private).await? else {
        laravel::abort!(404);
    };
    done.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Privacy {
    #[serde(default)]
    private: bool,
}

pub async fn update_source(
    Authenticated(user): Authenticated<User>,
    Params((id, source)): Params<(u64, u64)>,
    Valid(form): Valid<Privacy>,
) -> laravel::Result<Redirect> {
    if !sets::keep_private(user.id, id, source, form.private).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

pub async fn destroy_source(
    Authenticated(user): Authenticated<User>,
    Params((id, source)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    if !sets::remove_source(user.id, id, source).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Criterion {
    #[serde(default)]
    group: i64,
    #[serde(default)]
    field: String,
    #[serde(default)]
    value: String,
}

pub async fn store_criterion(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Criterion>,
) -> laravel::Result<Redirect> {
    let done = sets::add_criterion(user.id, id, form.group, &form.field, &form.value).await?;
    let Some(done) = done else {
        laravel::abort!(404);
    };
    done.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

pub async fn destroy_criterion(
    Authenticated(user): Authenticated<User>,
    Params((id, criterion)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    if !sets::remove_criterion(user.id, id, criterion).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Trial {
    /// A post's address or its id.
    #[serde(default)]
    post: String,
}

/// What one post meets of the set. Nothing is saved.
pub async fn test(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(id): Params<u64>,
    Valid(form): Valid<Trial>,
) -> laravel::Result<Json<Value>> {
    found(user.id, id).await?;
    let address = form.post.trim().trim_end_matches('/');
    let address = address.split(['?', '#']).next().unwrap_or_default();
    let public_id = address.rsplit('/').next().unwrap_or_default();
    // A post the reader may not read and one that never was read the same.
    let Some(tested) = sets::test(user.id, id, public_id, rules_apply(&session)).await? else {
        return Err(invalid("post", lang::get!("feedsets.post_unknown")));
    };

    Ok(Json(json!(tested)))
}
