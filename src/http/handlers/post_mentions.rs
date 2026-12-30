//! Mentions of people: names offered while writing, and the answers of those mentioned.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::posts::mentions::{self, Inbox, Removed};
use crate::models::User;

#[laravel::query]
pub struct Search {
    q: Option<String>,
}

#[laravel::query]
pub struct Checked {
    ids: Option<String>,
}

#[laravel::query]
pub struct View {
    view: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

pub async fn suggest(
    Authenticated(user): Authenticated<User>,
    Query(search): Query<Search>,
) -> laravel::Result<Json<Value>> {
    ensure_can_publish(&user)?;
    let people = mentions::suggest(user.id, search.q.as_deref().unwrap_or_default()).await?;

    Ok(Json(json!({ "people": people })))
}

/// Which of the people a draft mentions would not get a link.
pub async fn check(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<Checked>,
) -> laravel::Result<Json<Value>> {
    ensure_can_publish(&user)?;
    let ids: Vec<u64> = query
        .ids
        .unwrap_or_default()
        .split(',')
        .take(mentions::MAX_MENTIONS)
        .filter_map(|id| id.parse().ok())
        .collect();

    Ok(Json(
        json!({ "unavailable": mentions::unreachable(user.id, &ids).await? }),
    ))
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(query): Query<View>) -> laravel::Result<Page> {
    let view = Inbox::parse(query.view.as_deref().unwrap_or_default());
    let (reader, cursor) = (user.id, query.cursor);

    Ok(inertia::render(
        "Posts/Mentions",
        props! {
            "view" => view,
            entries => inertia::scroll_with(async move || mentions::inbox(reader, view, cursor).await)
                .match_on("data.id")
                .rescue(),
            "waiting" => mentions::waiting(user.id).await?,
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params((post, key)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    if !mentions::accept(user.id, &post, &key).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.mention_accepted")))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((post, key)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let status = match mentions::remove(user.id, &post, &key).await? {
        Removed::Declined => lang::get!("flash.mention_declined"),
        Removed::Plain => lang::get!("flash.mention_removed"),
        Removed::Cancelled => lang::get!("flash.mention_cancelled"),
        Removed::NotFound => laravel::abort!(404),
    };

    Ok(Redirect::back().with("status", status))
}
