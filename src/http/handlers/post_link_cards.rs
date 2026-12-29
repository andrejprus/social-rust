//! The card a post shows for one of its addresses.

use laravel::auth::{Auth, Authenticated};
use laravel::http::UploadedFile;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::Valid;

use super::posts::invalid;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::media;
use crate::domain::posts::cards::{self, CardSaved, CoverSaved, Settings};
use crate::domain::posts::{self, audience, coauthors, fetch, share};
use crate::models::{PostStage, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Card {
    #[validate(required, max_length(2000))]
    url: String,
    #[serde(default)]
    enabled: bool,
    #[validate(required, max_length(8))]
    variant: String,
    #[validate(required, max_length(8))]
    position: String,
    #[validate(max_length(200))]
    title: Option<String>,
    #[validate(max_length(500))]
    description: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Cover {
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

/// Back to where the form was: for a draft its own address, so that a composer opened as new
/// keeps showing the post it has stored.
async fn back(author: u64, id: &str) -> laravel::Result<Redirect> {
    let draft = posts::owned(author, id)
        .await?
        .is_some_and(|post| matches!(post.stage, PostStage::Draft | PostStage::Shelved));

    Ok(if draft {
        Redirect::to(format!("/posts/{id}/edit"))
    } else {
        Redirect::back()
    })
}

/// What the author's form starts from; `null` where the post names no address.
pub async fn edit(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Response> {
    let Some(post) = posts::owned(user.id, &id).await? else {
        laravel::abort!(404);
    };

    Ok(Json(cards::editing(&post).await?)
        .into_response()
        .with_header("cache-control", "private, no-store"))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Card>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let settings = Settings {
        url: form.url,
        enabled: form.enabled,
        variant: form.variant,
        position: form.position,
        title: form.title,
        description: form.description,
    };
    match cards::save(user.id, &id, settings).await? {
        CardSaved::Done => Ok(back(user.id, &id).await?.with("status", lang::get!("flash.card_saved"))),
        CardSaved::NotFound => laravel::abort!(404),
        CardSaved::BadAddress | CardSaved::NotInText => Err(invalid("url", lang::get!("link_card.not_in_text"))),
        CardSaved::Choice => Err(invalid("variant", lang::get!("posts.invalid_content"))),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    if !cards::remove(user.id, &id).await? {
        laravel::abort!(404);
    }

    Ok(back(user.id, &id)
        .await?
        .with("status", lang::get!("flash.card_removed")))
}

pub async fn store_cover(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Cover>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let bytes = form.image.bytes().await?.to_vec();
    match cards::set_cover(user.id, &id, bytes, &form.alt).await? {
        CoverSaved::Done => Ok(back(user.id, &id).await?.with("status", lang::get!("flash.card_saved"))),
        CoverSaved::NotFound => laravel::abort!(404),
        CoverSaved::Picture => Err(invalid("image", lang::get!("posts.picture_unreadable"))),
        CoverSaved::Alt => Err(invalid("alt", lang::get!("link_card.alt_required"))),
    }
}

pub async fn destroy_cover(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    if !cards::remove_cover(user.id, &id).await? {
        laravel::abort!(404);
    }

    Ok(back(user.id, &id).await?.with("status", lang::get!("flash.card_saved")))
}

/// Asks the page about itself again, at the author's request.
pub async fn refresh(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    let Some(card) = cards::owned_card(user.id, &id).await? else {
        laravel::abort!(404);
    };
    if !fetch::queue(&card).await? {
        return Err(invalid("url", lang::get!("link_card.previews_off")));
    }

    Ok(back(user.id, &id)
        .await?
        .with("status", lang::get!("flash.card_refreshing")))
}

#[laravel::query]
pub struct Shared {
    share: Option<String>,
}

/// A picture of a card, to whoever may read the post.
pub async fn picture(
    auth: Auth<User>,
    Params((id, kind)): Params<(String, String)>,
    Query(query): Query<Shared>,
) -> laravel::Result<Response> {
    let viewer = auth.user().await?.map(|user| user.id);
    let Some(post) = posts::find(&id).await? else {
        laravel::abort!(404);
    };
    let allowed = match query.share.as_deref() {
        Some(token) if share::opens(token, &post, viewer).await? => true,
        _ => audience::can_read(&post, viewer).await? || coauthors::can_preview(&post, viewer).await?,
    };
    if !allowed {
        laravel::abort!(404);
    }
    let Some(path) = cards::picture(&post, &kind).await? else {
        laravel::abort!(404);
    };

    Ok(media::path(&path)?
        .into_response()
        .with_header("cache-control", "private, no-store"))
}
