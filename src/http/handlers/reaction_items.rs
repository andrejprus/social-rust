//! One sign of a made set: its caption, taking it out and its badge.

use laravel::lang;
use laravel::prelude::*;

use super::reaction_sets::{designer, held, refused};
use crate::domain::media;
use crate::domain::reactions::sets;
use crate::models::{ReactionItem, ReactionSet, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Caption {
    #[validate(max_length(24))]
    label: String,
}

async fn item(id: u64) -> laravel::Result<(ReactionSet, ReactionItem)> {
    let Some(item) = ReactionItem::find(id).await? else {
        return Err(laravel::abort(404));
    };

    Ok((held(item.set_id).await?, item))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Caption>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    let (set, mut held) = item(id).await?;
    sets::relabel(&set, &mut held, &form.label).await?.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("reaction_sets.saved")))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    designer(&user)?;
    // Taking out what is already gone is done.
    let Some(found) = ReactionItem::find(id).await? else {
        return Ok(Redirect::back());
    };
    let mut set = held(found.set_id).await?;
    sets::remove_item(&mut set, found).await?.map_err(refused)?;

    Ok(Redirect::back())
}

/// A badge, for any member: it is drawn wherever the sign was given. One of a set still
/// being made is for the designers.
pub async fn image(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Response> {
    let (set, held) = item(id).await?;
    if set.published_at.is_none() {
        designer(&user)?;
    }

    Ok(media::path(&held.image_path)?
        .into_response()
        // The picture of an item never changes; a new one is a new item.
        .with_header("cache-control", "private, max-age=86400"))
}
