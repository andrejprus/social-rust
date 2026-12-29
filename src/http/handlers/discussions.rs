//! Replies across the discussions a member may read, narrowed by what is asked for.

use laravel::inertia::{self, ProvidesScrollMetadata, ScrollMetadata, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::domain::comments::search::{self, Filters};
use crate::domain::navigation;
use crate::models::User;

/// The longest word taken from an address.
const WORD_MAX: usize = 64;

#[laravel::query]
pub struct Looking {
    post: Option<String>,
    root: Option<String>,
    by: Option<String>,
    replies: Option<String>,
    visibility: Option<String>,
    only: Option<String>,
    cursor: Option<u64>,
}

impl Looking {
    fn filters(&self) -> Filters {
        let word = |value: &Option<String>| -> String {
            value
                .as_deref()
                .unwrap_or_default()
                .trim()
                .chars()
                .take(WORD_MAX)
                .collect()
        };

        Filters {
            post: word(&self.post),
            root: word(&self.root),
            by: word(&self.by),
            replies: word(&self.replies),
            visibility: word(&self.visibility),
            only: word(&self.only),
        }
    }
}

/// One page as the infinite scroll reads it.
#[derive(Serialize)]
struct Entries {
    data: Vec<search::Found>,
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

fn open() -> laravel::Result<()> {
    if !navigation::enabled("discussions") {
        laravel::abort!(404);
    }

    Ok(())
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(looking): Query<Looking>,
) -> laravel::Result<Response> {
    open()?;
    let filters = looking.filters();
    let (viewer, sought, before) = (user.id, filters.clone(), looking.cursor);

    Ok(inertia::render(
        "Discussions",
        props! {
            entries => inertia::scroll_with(async move || -> laravel::Result<Entries> {
                let (data, next) = search::page(viewer, &sought, before).await?;

                Ok(Entries {
                    data,
                    current: before.map(|before| before.to_string()),
                    next: next.map(|next| next.to_string()),
                })
            })
            .match_on("data.id")
            .rescue(),
            "filters" => filters,
        },
    )
    .into_response())
}

/// How many replies the filters being chosen would leave.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(looking): Query<Looking>,
) -> laravel::Result<Json<Value>> {
    open()?;

    Ok(Json(
        json!({ "count": search::count(user.id, &looking.filters()).await? }),
    ))
}
