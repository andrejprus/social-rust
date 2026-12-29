//! A published post: corrections, history, pins, archive, deletion and the way back.

use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;

use super::posts::{block_rules, blocks_of, content_error, invalid, widening_error};
use crate::config::posts::PostsConfig;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::login::internal_path;
use crate::domain::media;
use crate::domain::onboarding;
use crate::domain::posts::life::{self, Back, Corrected, Correction, Pinned, Thrown};
use crate::domain::posts::{self, blocks, content, view};
use crate::models::{MediaAsset, Post, User};

/// The screen that corrects a published post.
pub(super) async fn correcting(post: &Post) -> laravel::Result<Response> {
    let Some(mut view) = view::view(post, Some(post.author_id), None).await? else {
        laravel::abort!(404);
    };
    // The editor is given the text as written, never as a reader gets it.
    view.blocks = view::source(post).await?;
    let config = laravel::config();
    let limits = config.section::<PostsConfig>();

    Ok(inertia::render(
        "Posts/Edit",
        props! {
            "post" => view,
            "version" => post.version,
            "topics" => onboarding::offered_interests(),
            "languages" => posts::LANGUAGES,
            "maxChars" => limits.max_chars,
            "maxNote" => life::MAX_NOTE,
            "blockUses" => blocks::frequent(post.author_id).await?,
            "blockRules" => block_rules(),
        },
    )
    .into_response())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Correct {
    version: i64,
    #[serde(default)]
    blocks: Vec<serde_json::Value>,
    #[validate(max_length(8))]
    language: Option<String>,
    #[serde(default)]
    topics: Vec<String>,
    #[validate(max_length(300))]
    note: Option<String>,
    #[serde(default)]
    major: bool,
    #[serde(default)]
    history_public: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Correct>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let correction = Correction {
        version: form.version,
        blocks: blocks_of(&form.blocks)?,
        language: form.language.unwrap_or_default(),
        topics: form.topics,
        note: form.note.unwrap_or_default(),
        major: form.major,
        history_public: form.history_public,
    };
    match life::edit(user.id, &id, correction).await? {
        Corrected::Done => Ok(Redirect::to(format!("/posts/{id}")).with("status", lang::get!("flash.post_corrected"))),
        Corrected::NotFound => laravel::abort!(404),
        Corrected::Stale => Err(invalid("version", lang::get!("posts.stale"))),
        Corrected::Content(error) => Err(content_error(error)),
        Corrected::Media => Err(invalid("blocks", lang::get!("posts.picture_unusable"))),
        Corrected::UnknownTopic => Err(invalid("topics", lang::get!("follow.unknown_topic"))),
        Corrected::Voted => Err(invalid("blocks", lang::get!("poll.locked"))),
    }
}

/// How a post was corrected, for its author and, where they opened it, its readers.
pub async fn history(auth: Auth<User>, Params(id): Params<String>) -> laravel::Result<Response> {
    let viewer = auth.user().await?.map(|user| user.id);
    let Some(post) = posts::find(&id).await? else {
        laravel::abort!(404);
    };
    let Some(versions) = life::history(&post, viewer).await? else {
        return super::posts::missing(&post, viewer).await;
    };

    Ok(inertia::render(
        "Posts/History",
        props! {
            "post" => post.public_id.clone(),
            "own" => viewer == Some(post.author_id),
            "public" => post.history_public,
            "versions" => versions,
        },
    )
    .into_response()
    .with_header("cache-control", "private, no-store")
    .with_header("x-robots-tag", "noindex"))
}

/// A picture as one version of the post had it, to whoever may see that version.
pub async fn history_picture(
    auth: Auth<User>,
    Params((id, number, asset)): Params<(String, i64, u64)>,
) -> laravel::Result<Response> {
    let viewer = auth.user().await?.map(|user| user.id);
    let Some(post) = posts::find(&id).await? else {
        laravel::abort!(404);
    };
    let named = life::history(&post, viewer)
        .await?
        .unwrap_or_default()
        .iter()
        .find(|version| version.number == number)
        .is_some_and(|version| content::media_of(&version.blocks).contains(&asset));
    if !named {
        laravel::abort!(404);
    }
    let Some(asset) = MediaAsset::find(asset).await? else {
        laravel::abort!(404);
    };
    Ok(media::file(&asset)?
        .with_header("cache-control", "private, no-cache")
        .into_response())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Pin {
    #[serde(default)]
    days: i64,
    #[validate(max_length(32))]
    replace: Option<String>,
}

pub async fn pin(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Pin>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    match life::pin(user.id, &id, form.days, form.replace.as_deref()).await? {
        Pinned::Done => Ok(Redirect::back().with("status", lang::get!("flash.post_pinned"))),
        Pinned::NotFound => laravel::abort!(404),
        Pinned::BadDuration => Err(invalid("days", lang::get!("posts.pin_bad_duration"))),
        Pinned::Full => Err(invalid("replace", lang::get!("posts.pin_full"))),
    }
}

pub async fn unpin(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !life::unpin(user.id, &id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.post_unpinned")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Position {
    #[serde(default)]
    up: bool,
}

pub async fn move_pin(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Position>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !life::move_pin(user.id, &id, form.up).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back())
}

pub async fn archive(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !life::archive(user.id, &id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.post_archived")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Confirmed {
    #[serde(default)]
    confirm_widening: bool,
}

fn back(outcome: Back, done: String) -> laravel::Result<Redirect> {
    match outcome {
        Back::Done => Ok(Redirect::back().with("status", done)),
        Back::NotFound => laravel::abort!(404),
        Back::Confirm(reach) => Err(widening_error(reach)),
    }
}

pub async fn unarchive(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Confirmed>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;

    back(
        life::unarchive(user.id, &id, form.confirm_widening).await?,
        lang::get!("flash.post_unarchived"),
    )
}

#[laravel::input]
#[validate(authenticated)]
pub struct Discard {
    #[validate(max_length(500))]
    from: Option<String>,
}

/// Deletes a post; it can be had back for a while.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Discard>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let status = match life::trash(user.id, &id).await? {
        Thrown::Trashed => lang::get!("flash.post_trashed"),
        Thrown::Deleted => lang::get!("flash.draft_discarded"),
        Thrown::NotFound => laravel::abort!(404),
    };
    // Never back to the page of the post itself, which is gone now.
    let to = form
        .from
        .as_deref()
        .and_then(|from| internal_path(from, ""))
        .filter(|path| !path.starts_with(&format!("/posts/{id}")));

    Ok(Redirect::to(to.unwrap_or_else(|| "/posts".to_owned())).with("status", status))
}

pub async fn restore(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Confirmed>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;

    back(
        life::restore(user.id, &id, form.confirm_widening).await?,
        lang::get!("flash.post_restored"),
    )
}

pub async fn purge(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !life::purge(user.id, &id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.post_purged")))
}
