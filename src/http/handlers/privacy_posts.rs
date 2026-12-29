//! The part of the privacy screen about posts: the audience of new ones and narrowing old
//! ones. The owner's own screen only.

use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::posts::invalid;
use crate::domain::posts::bulk;
use crate::domain::privacy::center::{self, Outcome};
use crate::models::{Audience, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Defaults {
    view: String,
    comment: String,
    #[serde(default)]
    shareable: bool,
    #[serde(default)]
    confirm_widening: bool,
}

#[laravel::query]
pub struct Older {
    before: Option<String>,
    audience: Option<String>,
    zone: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Narrowing {
    #[validate(required, max_length(10))]
    before: String,
    audience: String,
    #[validate(max_length(64))]
    zone: Option<String>,
    #[serde(default)]
    confirmed: bool,
}

/// The audiences a new post may start with. A chosen list is made per post.
const OFFERED: [Audience; 5] = [
    Audience::Everyone,
    Audience::Members,
    Audience::Friends,
    Audience::Close,
    Audience::OnlyMe,
];

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Defaults>,
) -> laravel::Result<Redirect> {
    let offered = |value: &str| Audience::parse(value).filter(|audience| OFFERED.contains(audience));
    let (Some(view), Some(comment)) = (offered(&form.view), offered(&form.comment)) else {
        return Err(invalid("view", lang::get!("posts.unknown_audience")));
    };

    match center::set_post_defaults(user.id, view, comment, form.shareable, form.confirm_widening).await? {
        Outcome::Done => Ok(Redirect::back().with("status", lang::get!("flash.privacy_saved"))),
        Outcome::NotFound => laravel::abort!(404),
        Outcome::Widens(_) => Err(invalid("confirm_widening", lang::get!("privacy.defaults_widen"))),
    }
}

fn target(audience: &str) -> Option<Audience> {
    Audience::parse(audience).filter(|audience| bulk::TARGETS.contains(audience))
}

/// How many older posts a change would touch, before anything is changed.
pub async fn preview(
    Authenticated(user): Authenticated<User>,
    Query(older): Query<Older>,
) -> laravel::Result<Json<Value>> {
    let day = older.before.unwrap_or_default();
    let until = bulk::until(&day, older.zone.as_deref().unwrap_or_default());
    let found = match (until, older.audience.as_deref().and_then(target)) {
        (Some(until), Some(target)) => bulk::preview(user.id, until, target).await?,
        _ => bulk::Preview::default(),
    };

    Ok(Json(json!(found)))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Narrowing>,
) -> laravel::Result<Redirect> {
    let Some(target) = target(&form.audience) else {
        return Err(invalid("audience", lang::get!("posts.unknown_audience")));
    };
    let Some(until) = bulk::until(&form.before, form.zone.as_deref().unwrap_or_default()) else {
        return Err(invalid("before", lang::get!("privacy.bulk_no_day")));
    };
    if !form.confirmed {
        return Err(invalid("confirmed", lang::get!("privacy.bulk_confirm_needed")));
    }
    if bulk::start(user.id, until, target).await?.is_none() {
        return Err(invalid("before", lang::get!("privacy.bulk_busy")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.bulk_started")))
}
