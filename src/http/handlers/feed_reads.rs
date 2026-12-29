//! What the reader marks as read, and the history of what they had on their screen. Every row
//! is the asker's own; a post one may not read answers as one that does not exist.

use laravel::inertia::{self, ProvidesScrollMetadata, ScrollMetadata, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::domain::feed::{prefs, reads};
use crate::models::User;

/// The longest words a history is searched for.
const SEARCH_MAX: usize = 100;

fn done(found: bool) -> laravel::Result<Json<Value>> {
    if !found {
        laravel::abort!(404);
    }

    Ok(Json(json!({ "ok": true })))
}

pub async fn read(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
) -> laravel::Result<Json<Value>> {
    done(reads::mark(user.id, &post, true).await?)
}

pub async fn unread(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
) -> laravel::Result<Json<Value>> {
    done(reads::mark(user.id, &post, false).await?)
}

#[laravel::input]
#[validate(authenticated)]
pub struct Boundary {
    post: String,
}

/// Marks everything up to one post as read.
pub async fn boundary(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Boundary>,
) -> laravel::Result<Json<Value>> {
    done(reads::mark_until(user.id, &form.post).await?)
}

#[laravel::query]
pub struct Looking {
    q: Option<String>,
    cursor: Option<String>,
}

/// One page as the infinite scroll reads it.
#[derive(Serialize)]
struct Entries {
    data: Vec<reads::Entry>,
    #[serde(skip)]
    current: Option<String>,
    #[serde(skip)]
    next: Option<String>,
}

impl ProvidesScrollMetadata for Entries {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors("cursor", None, self.next.clone(), self.current.clone())
    }
}

pub async fn history(
    Authenticated(user): Authenticated<User>,
    Query(looking): Query<Looking>,
) -> laravel::Result<Response> {
    let words: String = looking.q.unwrap_or_default().chars().take(SEARCH_MAX).collect();
    let after = looking.cursor.as_deref().and_then(reads::After::decode);
    let current = after.map(|after| after.encode());
    let settings = prefs::cached_settings(user.id).await?;
    let (viewer, sought) = (user.id, words.clone());

    Ok(inertia::render(
        "Feed/History",
        props! {
            entries => inertia::scroll_with(async move || -> laravel::Result<Entries> {
                let (data, next) = reads::history(viewer, &sought, after).await?;

                Ok(Entries {
                    data,
                    current,
                    next: next.map(|next| next.encode()),
                })
            })
            .match_on("data.id")
            .rescue(),
            "q" => words,
            "private" => settings.history_private,
            "days" => settings.history_days,
        },
    )
    .into_response())
}

pub async fn forget(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
) -> laravel::Result<Json<Value>> {
    done(reads::forget(user.id, &post).await?)
}
