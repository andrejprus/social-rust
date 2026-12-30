//! Whom one follows and who follows one. Every id is checked against the reader.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::circles;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::follows::{self, Filters, Followed, Preferred, Side};
use crate::domain::friends::requests;
use crate::domain::onboarding;
use crate::domain::profiles::{self, Seen};
use crate::models::User;

/// Which follows to list, taken from the address as it is.
#[laravel::query]
pub struct Chosen {
    kind: Option<String>,
    status: Option<String>,
    from: Option<String>,
    to: Option<String>,
    zone: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

impl Chosen {
    fn filters(self) -> Filters {
        Filters {
            kind: self.kind.unwrap_or_default(),
            status: self.status.unwrap_or_default(),
            from: self.from.unwrap_or_default(),
            to: self.to.unwrap_or_default(),
            zone: self.zone.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Follow {
    author: u64,
    /// Where the button stood: a suggestion or an address can be taken back later.
    via: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Batch {
    #[serde(default)]
    authors: Vec<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Preferences {
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    hide_reposts: bool,
    #[serde(default)]
    originals_only: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Pause {
    /// The day the updates come back; absent until resumed by hand.
    until: Option<Date>,
}

#[laravel::query]
pub struct Tab {
    tab: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// The one answer to every refusal, so that no reason is told.
fn answer(followed: Followed) -> laravel::Result<Redirect> {
    let message = match followed {
        Followed::Followed => lang::get!("flash.followed"),
        Followed::Requested => lang::get!("flash.follow_requested"),
        Followed::Already => lang::get!("flash.already_following"),
        Followed::Unavailable => return Err(invalid("follow", lang::get!("follow.unavailable"))),
    };

    Ok(Redirect::back().with("status", message))
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let cursor = chosen.cursor.clone();
    let filters = chosen.filters();
    let (owner, narrowed) = (user.id, filters.clone());

    Ok(inertia::render(
        "Following/Index",
        props! {
            follows => inertia::scroll_with(async move || follows::list(owner, &narrowed, cursor).await)
                .match_on("data.id")
                .rescue(),
            "total" => follows::cached_count(user.id, &filters).await?,
            "filters" => filters,
            "tomorrow" => requests::today().tomorrow()?,
            "topics" => onboarding::offered_interests(),
            "pinned" => circles::pinned(user.id).await?,
        },
    ))
}

pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(
        json!({ "count": follows::cached_count(user.id, &chosen.filters()).await? }),
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Follow>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;

    let via = form.via.unwrap_or_default();

    answer(follows::follow_via(user.id, form.author, &via).await?)
}

/// Unfollows several at once.
pub async fn destroy_many(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Batch>,
) -> laravel::Result<Redirect> {
    let gone = follows::unfollow(user.id, &form.authors).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.unfollowed_count", count = gone)))
}

/// Unfollows, or withdraws a waiting request. Repeating it changes nothing.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(author): Params<u64>,
) -> laravel::Result<Redirect> {
    follows::unfollow(user.id, &[author]).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.unfollowed")))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(author): Params<u64>,
    Valid(form): Valid<Preferences>,
) -> laravel::Result<Redirect> {
    match follows::prefer(user.id, author, form.topics, form.hide_reposts, form.originals_only).await? {
        Preferred::Done => Ok(Redirect::back().with("status", lang::get!("flash.follow_saved"))),
        Preferred::NotFollowing => laravel::abort!(404),
        Preferred::UnknownTopic => Err(invalid("topics", lang::get!("follow.unknown_topic"))),
    }
}

pub async fn pause(
    Authenticated(user): Authenticated<User>,
    Params(author): Params<u64>,
    Valid(form): Valid<Pause>,
) -> laravel::Result<Redirect> {
    if form.until.is_some_and(|until| until <= requests::today()) {
        return Err(invalid("until", lang::get!("follow.until_future")));
    }
    if !follows::pause(user.id, author, form.until).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.follow_paused")))
}

pub async fn resume(
    Authenticated(user): Authenticated<User>,
    Params(author): Params<u64>,
) -> laravel::Result<Redirect> {
    if !follows::resume(user.id, author).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.follow_resumed")))
}

pub async fn approve(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !follows::approve(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.follow_approved")))
}

/// Refuses a waiting request or removes a follower.
pub async fn remove(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !follows::remove(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.follower_removed")))
}

/// Somebody's followers and followed authors, as far as they share them. Members only.
pub async fn of_profile(
    Authenticated(user): Authenticated<User>,
    Params(handle): Params<String>,
    Query(tab): Query<Tab>,
) -> laravel::Result<Response> {
    let Some((Seen::Card(card), owner)) = profiles::seen_at(&handle.to_lowercase(), Some(user.id)).await? else {
        laravel::abort!(404);
    };
    if owner == user.id {
        return Ok(Redirect::to("/following?kind=followers").into_response());
    }
    let side = if tab.tab.as_deref() == Some("following") {
        Side::Following
    } else {
        Side::Followers
    };

    let shown = follows::shared_with(owner, user.id, side).await?;
    let count = match &shown {
        Some(wanted) => follows::shared_count(wanted.clone()).await?,
        None => 0,
    };
    let (viewer, cursor) = (user.id, tab.cursor);
    let people = match shown {
        Some(wanted) => inertia::scroll_with(async move || follows::shared_page(viewer, side, wanted, cursor).await)
            .match_on("data.id")
            .rescue(),
        None => inertia::null(),
    };

    Ok(inertia::render(
        "Following/OfProfile",
        props! {
            "owner" => json!({ "name": card.name, "handle": card.handle }),
            "tab" => if side == Side::Following { "following" } else { "followers" },
            "people" => people,
            "count" => count,
        },
    )
    .into_response())
}
