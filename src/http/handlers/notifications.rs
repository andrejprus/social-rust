//! The list of what an account is told of, and the small answers behind the bell. Every row is
//! looked up together with its owner: somebody else's is not found.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::notifications::NotificationsConfig;
use crate::domain::login as sign_in;
use crate::domain::notifications::{Topic, access, inbox, manage, push};
use crate::models::User;

/// What to show of the list, taken from the address as it is.
#[laravel::query]
pub struct Chosen {
    status: Option<String>,
    topic: Option<String>,
    source: Option<String>,
    priority: Option<String>,
    group: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

impl Chosen {
    fn filters(self) -> inbox::Filters {
        inbox::Filters {
            status: self.status.unwrap_or_default(),
            topic: self.topic.unwrap_or_default(),
            source: self.source.unwrap_or_default(),
            priority: self.priority.unwrap_or_default(),
            group: self.group.unwrap_or_default(),
        }
    }
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let cursor = chosen.cursor.clone();
    let filters = chosen.filters();
    let (owner, narrowed) = (user.id, filters.clone());
    let topics: Vec<&str> = Topic::ALL.iter().map(|topic| topic.as_str()).collect();

    Ok(inertia::render(
        "Notifications/Index",
        props! {
            // What "Mark all as read" covers: nothing that arrives after this page.
            "asOf" => laravel::now().timestamp(),
            "pinned" => inbox::pinned(user.id, &filters).await?,
            items => inertia::scroll_with(async move || inbox::list(owner, &narrowed, cursor).await)
                .match_on("data.id")
                .rescue(),
            "filters" => filters,
            "topics" => topics,
            "noisy" => manage::noisy(user.id).await?,
        },
    ))
}

/// Asked by the filter panel before the filters are applied.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(
        json!({ "count": inbox::count(user.id, &chosen.filters()).await? }),
    ))
}

/// The number on the bell. While push is on it also notes this browser as in use and names
/// what was read, so that alerts still shown for it can be closed.
pub async fn summary(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Json<Value>> {
    let mut answer = json!({ "unread": inbox::unread(user.id).await? });
    if laravel::config().section::<NotificationsConfig>().push_active() {
        if let Some(device) = request.cookie(sign_in::DEVICE_COOKIE) {
            push::heartbeat(user.id, &device).await?;
        }
        answer["read"] = json!(inbox::read_lately(user.id).await?);
    }

    Ok(Json(answer))
}

pub async fn panel(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({
        "asOf": laravel::now().timestamp(),
        "items": inbox::latest(user.id).await?,
        "unread": inbox::unread(user.id).await?,
    })))
}

/// Opens what an event is about: the right to it is asked first, then it is read and the
/// reader is sent on. What is no longer there leads back to the list, which says so.
pub async fn open(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let Some(row) = inbox::find(user.id, id).await? else {
        laravel::abort!(404);
    };
    let shown = access::resolve(user.id, &row).await?;
    inbox::set_read(user.id, id, true).await?;

    Ok(match shown {
        Some(shown) => Redirect::to(&shown.url),
        None => Redirect::to("/notifications").with("status", lang::get!("notification.unavailable")),
    })
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !inbox::delete(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("notification.deleted")))
}
