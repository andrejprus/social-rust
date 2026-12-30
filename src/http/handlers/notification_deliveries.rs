//! What became of the mails and pushes about one's own events.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::notifications::delivery::{self, HistoryFilters};
use crate::models::User;

#[laravel::query]
pub struct Chosen {
    channel: Option<String>,
    state: Option<String>,
    error: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

impl Chosen {
    fn filters(self) -> HistoryFilters {
        HistoryFilters {
            channel: self.channel.unwrap_or_default(),
            state: self.state.unwrap_or_default(),
            error: self.error.unwrap_or_default(),
        }
    }
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let cursor = chosen.cursor.clone();
    let filters = chosen.filters();
    let (owner, narrowed) = (user.id, filters.clone());

    Ok(inertia::render(
        "Settings/Deliveries",
        props! {
            items => inertia::scroll_with(async move || delivery::history(owner, &narrowed, cursor).await)
                .match_on("data.id")
                .rescue(),
            "filters" => filters,
            "states" => delivery::STATES,
            "errorKinds" => delivery::ERRORS,
        },
    ))
}

/// Asked by the filter panel before the filters are applied.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(
        json!({ "count": delivery::history_count(user.id, &chosen.filters()).await? }),
    ))
}
