//! The own picture of a set: put on and taken off by its owner, shown to them and to whoever
//! looks at the set through its link.

use laravel::http::UploadedFile;
use laravel::lang;
use laravel::prelude::*;

use super::feed_sets::invalid;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::feed::covers::{self, Saved};
use crate::domain::media;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(required, max_length(300))]
    alt: String,
    #[validate(
        required,
        image,
        mimes("jpg", "png", "webp"),
        max_kilobytes(8192),
        label = "attribute.image"
    )]
    image: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Upload>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let bytes = form.image.bytes().await?.to_vec();
    match covers::set(user.id, id, bytes, &form.alt).await? {
        Saved::Done => Ok(Redirect::back().with("status", lang::get!("flash.set_saved"))),
        Saved::NotFound => laravel::abort!(404),
        Saved::Picture => Err(invalid("image", lang::get!("posts.picture_unreadable"))),
        Saved::Alt => Err(invalid("alt", lang::get!("link_card.alt_required"))),
    }
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !covers::remove(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

#[laravel::query]
pub struct Looked {
    share: Option<String>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Query(looked): Query<Looked>,
) -> laravel::Result<Response> {
    let Some(path) = covers::path_for(user.id, id, looked.share.as_deref()).await? else {
        laravel::abort!(404);
    };

    Ok(media::path(&path)?
        .into_response()
        .with_header("cache-control", "private, no-store"))
}
