//! Passing a set on: its link, what others see behind it, their copies and the changes they
//! take over.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::feed_sets::{found, refused};
use crate::domain::feed::{covers, sets};
use crate::models::User;

pub async fn publish(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !sets::publish(user.id, id, true).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.set_shared")))
}

pub async fn unpublish(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !sets::publish(user.id, id, false).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.set_unshared")))
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(token): Params<String>) -> laravel::Result<Page> {
    let Some(set) = sets::shared(user.id, &token).await? else {
        laravel::abort!(404);
    };
    let public = sets::public_part(user.id, &set).await?;
    let owner = sets::visible(user.id, &[set.user_id]).await?.pop();
    let criteria: Vec<Value> = public
        .criteria
        .iter()
        .map(|(group, field, value)| json!({ "group": group, "field": field, "value": value }))
        .collect();

    Ok(inertia::render(
        "Feed/SharedSet",
        props! {
            "set" => json!({
                "name": set.name,
                "description": set.description,
                "cover": set.cover,
                "picture": covers::picture(&set, Some(&token)),
                "windowDays": set.window_days,
                "matchAll": set.match_all,
            }),
            "owner" => owner,
            "own" => set.user_id == user.id,
            "authors" => public.authors,
            "topics" => public.topics,
            "criteria" => criteria,
            "token" => token,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Copy {
    #[serde(default)]
    follow_updates: bool,
}

pub async fn copy(
    Authenticated(user): Authenticated<User>,
    Params(token): Params<String>,
    Valid(form): Valid<Copy>,
) -> laravel::Result<Redirect> {
    let Some(done) = sets::copy(user.id, &token, form.follow_updates).await? else {
        laravel::abort!(404);
    };
    let id = done.map_err(refused)?;

    Ok(Redirect::to(format!("/feed/sets/{id}")).with("status", lang::get!("flash.set_copied")))
}

/// A personal branch of one's own set.
pub async fn fork(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let set = found(user.id, id).await?;
    let name = lang::get!("feedsets.fork_name", name = set.name);
    let Some(done) = sets::fork(user.id, id, name).await? else {
        laravel::abort!(404);
    };
    let copy = done.map_err(refused)?;

    Ok(Redirect::to(format!("/feed/sets/{copy}")).with("status", lang::get!("flash.set_copied")))
}

/// Takes over what changed in the set this one was copied from.
pub async fn apply(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(applied) = sets::apply_update(user.id, id).await? else {
        laravel::abort!(404);
    };
    let status = match applied {
        true => lang::get!("flash.set_updated"),
        false => lang::get!("flash.set_current"),
    };

    Ok(Redirect::back().with("status", status))
}
