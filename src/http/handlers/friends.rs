//! One's own friends, one friend, and the friend list on somebody's profile.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::circles;
use crate::domain::friends::list::{self, Filters, Kept, Saved};
use crate::domain::friends::{self, introductions, requests, together};
use crate::domain::profiles::{self, Seen};
use crate::domain::registration::VisibleText;
use crate::models::User;

/// What to show of the list, taken from the address as it is.
#[laravel::query]
pub struct Chosen {
    from: Option<String>,
    to: Option<String>,
    sort: Option<String>,
    circle: Option<String>,
    place: Option<String>,
    workplace: Option<String>,
    zone: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

impl Chosen {
    fn filters(self) -> Filters {
        Filters {
            from: self.from.unwrap_or_default(),
            to: self.to.unwrap_or_default(),
            sort: self.sort.unwrap_or_default(),
            circle: self.circle.unwrap_or_default(),
            place: self.place.unwrap_or_default(),
            workplace: self.workplace.unwrap_or_default(),
            zone: self.zone.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Preferences {
    #[validate(max_length(100), VisibleText, label = "attribute.alias")]
    alias: Option<String>,
    #[validate(max_length(1000), label = "attribute.note")]
    note: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    posts_muted: bool,
    remind_on: Option<Date>,
    #[serde(default)]
    hide_anniversary: bool,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let cursor = chosen.cursor.clone();
    let filters = chosen.filters();
    let (owner, narrowed) = (user.id, filters.clone());

    Ok(inertia::render(
        "Friends/Index",
        props! {
            friends => inertia::scroll_with(async move || list::list(owner, &narrowed, cursor).await)
                .match_on("data.id")
                .rescue(),
            "total" => list::cached_count(user.id, &Filters::default()).await?,
            "filters" => filters,
            "reminders" => list::reminders(user.id).await?,
            reconnect => inertia::defer(async move || list::reconnect(owner).await).rescue(),
            "introductions" => introductions::waiting(user.id).await?,
            // Up to hundreds of people, wanted only for introducing two of them.
            choices => inertia::defer(async move || list::choices(owner).await).rescue(),
            "circles" => circles::choices(user.id).await?,
            "pinned" => circles::pinned(user.id).await?,
        },
    ))
}

/// Asked by the filter panel before the filters are applied.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(
        json!({ "count": list::cached_count(user.id, &chosen.filters()).await? }),
    ))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Query(at): Query<At>,
) -> laravel::Result<Page> {
    let Some(friend) = list::friend(user.id, id).await? else {
        laravel::abort!(404);
    };

    let viewer = user.id;

    Ok(inertia::render(
        "Friends/Show",
        props! {
            "friend" => friend,
            "today" => requests::today(),
            chronicle => inertia::scroll_with(async move || together::chronicle(viewer, id, at.cursor).await)
                .match_on("data.id")
                .rescue(),
            photos => inertia::defer(async move || together::public_photos(viewer, id).await).rescue(),
            "pinned" => circles::pinned(user.id).await?,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Ending {
    /// Go on following them, where their settings allow it.
    keep_follow: Option<bool>,
}

/// Ends a friendship. Asked twice, or about somebody who is not a friend, it changes nothing.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Ending>,
) -> laravel::Result<Redirect> {
    let ended = list::unfriend(user.id, id, form.keep_follow.unwrap_or(true)).await?;
    let back = Redirect::to("/friends");

    Ok(if ended {
        back.with("status", lang::get!("flash.friend_removed"))
    } else {
        back
    })
}

pub async fn update_preferences(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Preferences>,
) -> laravel::Result<Redirect> {
    let kept = Kept {
        alias: form.alias,
        note: form.note,
        pinned: form.pinned,
        posts_muted: form.posts_muted,
        remind_on: form.remind_on,
        hide_anniversary: form.hide_anniversary,
    };

    match list::keep(user.id, id, kept).await? {
        Saved::Done => Ok(Redirect::back().with("status", lang::get!("flash.friend_saved"))),
        Saved::NotFriend => laravel::abort!(404),
        Saved::PastReminder => Err(invalid("remind_on", lang::get!("friends.past_reminder"))),
    }
}

pub async fn destroy_reminder(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<Redirect> {
    if !list::dismiss_reminder(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.reminder_dismissed")))
}

/// Puts off the offer to get back in touch with a friend.
pub async fn destroy_reconnect(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<Redirect> {
    if !list::put_off(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.reconnect_put_off")))
}

#[laravel::query]
pub struct At {
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

/// The friends of somebody whose profile the reader may see, as far as they share the list.
pub async fn of_profile(
    Authenticated(user): Authenticated<User>,
    Params(address): Params<String>,
    Query(at): Query<At>,
) -> laravel::Result<Response> {
    let Some((Seen::Card(card), owner)) = profiles::seen_at(&address.to_lowercase(), Some(user.id)).await? else {
        laravel::abort!(404);
    };
    if owner == user.id {
        return Ok(Redirect::to("/friends").into_response());
    }

    let shown = list::shown_to_visitor(owner, user.id).await?;
    // Nothing about a list that is not shared, not even how much of it the reader would know.
    let (count, mutual) = match &shown {
        Some(wanted) => (
            list::visitor_count(wanted.clone()).await?,
            friends::mutual_count(user.id, owner).await?,
        ),
        None => (0, 0),
    };
    let (viewer, cursor) = (user.id, at.cursor);
    let listed = match shown {
        Some(wanted) => inertia::scroll_with(async move || list::visitor_page(viewer, wanted, cursor).await)
            .match_on("data.id")
            .rescue(),
        None => inertia::null(),
    };

    Ok(inertia::render(
        "Friends/OfProfile",
        props! {
            "owner" => json!({ "name": card.name, "handle": card.handle }),
            "friends" => listed,
            "count" => count,
            "mutual" => mutual,
        },
    )
    .into_response())
}
