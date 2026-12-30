//! One's own circles of friends. Every address is checked against the reader: another
//! person's circle does not exist for them.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::background;
use crate::domain::circles::{self, Combine, Details, Filters, Outcome};
use crate::domain::registration::VisibleText;
use crate::models::{CircleColor, CircleSymbol, User};

/// Which friends to list, taken from the address as it is.
#[laravel::query]
pub struct Chosen {
    circle: Option<String>,
    membership: Option<String>,
}

impl Chosen {
    fn filters(self) -> Filters {
        Filters {
            circle: self.circle.unwrap_or_default(),
            membership: self.membership.unwrap_or_default(),
        }
    }
}

#[laravel::query]
pub struct Pair {
    first: Option<u64>,
    second: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CircleForm {
    #[validate(required, max_length(50), VisibleText, label = "attribute.circle_name")]
    name: String,
    color: CircleColor,
    symbol: CircleSymbol,
    #[serde(default)]
    restricted: bool,
    #[serde(default)]
    include_new_friends: bool,
    #[serde(default)]
    pinned: bool,
    /// The owner has read the warning and agrees.
    #[serde(default)]
    confirmed: bool,
}

impl CircleForm {
    fn details(&self) -> Details {
        Details {
            name: self.name.clone(),
            color: self.color,
            symbol: self.symbol,
            restricted: self.restricted,
            include_new_friends: self.include_new_friends,
            pinned: self.pinned,
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Members {
    #[serde(default)]
    ids: Vec<u64>,
    #[serde(default)]
    confirmed: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Transfer {
    to: u64,
    #[serde(default)]
    ids: Vec<u64>,
    #[serde(default)]
    confirmed: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Combination {
    how: Combine,
    first: Option<u64>,
    second: Option<u64>,
    #[validate(required, max_length(50), VisibleText, label = "attribute.circle_name")]
    name: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Reversal {
    #[validate(required, max_length(40))]
    batch: String,
    #[serde(default)]
    confirmed: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Deletion {
    /// The circle that takes this one's place in audience rules.
    replacement: Option<u64>,
    #[serde(default)]
    confirmed: bool,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// The answer to a change: `done` is where it leads and what it says.
fn answer(outcome: Outcome, done: impl FnOnce(u64) -> Redirect) -> laravel::Result<Redirect> {
    match outcome {
        Outcome::Done(id) => Ok(done(id)),
        Outcome::NotFound => laravel::abort!(404),
        Outcome::NameTaken => Err(invalid("name", lang::get!("circles.name_taken"))),
        Outcome::TooMany => Err(invalid("name", lang::get!("circles.too_many"))),
        Outcome::Needs(warning) => Err(invalid("confirmed", warning.message())),
    }
}

fn saved(message: String) -> impl FnOnce(u64) -> Redirect {
    move |_| Redirect::back().with("status", message)
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let filters = chosen.filters();

    Ok(inertia::render(
        "Circles/Index",
        props! {
            "pinned" => circles::pinned(user.id).await?,
            "circles" => circles::summaries(user.id).await?,
            "friends" => circles::friends_page(user.id, &filters).await?,
            "total" => circles::cached_count(user.id, &Filters::default()).await?,
            "filters" => filters,
        },
    ))
}

/// Asked by the filter panel before the filters are applied.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(
        json!({ "count": circles::cached_count(user.id, &chosen.filters()).await? }),
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<CircleForm>,
) -> laravel::Result<Redirect> {
    answer(circles::create(user.id, form.details()).await?, |id| {
        Redirect::to(format!("/circles/{id}")).with("status", lang::get!("flash.circle_created"))
    })
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    let Some(circle) = circles::find(user.id, id).await? else {
        laravel::abort!(404);
    };
    let others: Vec<_> = circles::summaries(user.id)
        .await?
        .into_iter()
        .filter(|other| other.id != id)
        .collect();

    let members = circles::members(user.id, id).await?;
    let ids: Vec<u64> = members.iter().map(|person| person.id).collect();

    Ok(inertia::render(
        "Circles/Show",
        props! {
            "pinned" => circles::pinned(user.id).await?,
            "circle" => json!({
                "id": circle.id,
                "name": circle.name,
                "color": circle.color,
                "symbol": circle.symbol,
                "restricted": circle.restricted,
                "includeNewFriends": circle.include_new_friends,
                "pinned": circle.pinned,
            }),
            "members" => members,
            "schools" => background::schools(user.id, &ids).await?,
            "outsiders" => circles::outsiders(user.id, id).await?,
            "others" => others,
            "history" => circles::history(user.id, id).await?,
            "undo" => circles::undoable(id).await?,
            "usage" => circles::usage(user.id, &circle).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<CircleForm>,
) -> laravel::Result<Redirect> {
    answer(
        circles::update(user.id, id, form.details(), form.confirmed).await?,
        saved(lang::get!("flash.circle_saved")),
    )
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Deletion>,
) -> laravel::Result<Redirect> {
    answer(
        circles::delete(user.id, id, form.replacement, form.confirmed).await?,
        |_| Redirect::to("/circles").with("status", lang::get!("flash.circle_deleted")),
    )
}

pub async fn add_members(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Members>,
) -> laravel::Result<Redirect> {
    answer(
        circles::add(user.id, id, &form.ids, form.confirmed).await?,
        saved(lang::get!("flash.circle_saved")),
    )
}

pub async fn remove_members(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Members>,
) -> laravel::Result<Redirect> {
    answer(
        circles::remove(user.id, id, &form.ids, form.confirmed).await?,
        saved(lang::get!("flash.circle_saved")),
    )
}

pub async fn transfer(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Transfer>,
) -> laravel::Result<Redirect> {
    answer(
        circles::transfer(user.id, id, form.to, &form.ids, form.confirmed).await?,
        saved(lang::get!("flash.circle_saved")),
    )
}

pub async fn reverse(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Reversal>,
) -> laravel::Result<Redirect> {
    answer(
        circles::reverse(user.id, id, &form.batch, form.confirmed).await?,
        saved(lang::get!("flash.circle_undone")),
    )
}

pub async fn compare(Authenticated(user): Authenticated<User>, Query(pair): Query<Pair>) -> laravel::Result<Page> {
    let compared = match (pair.first, pair.second) {
        (Some(first), Some(second)) => {
            let Some(compared) = circles::compare(user.id, first, second).await? else {
                laravel::abort!(404);
            };
            Some(compared)
        }
        _ => None,
    };

    Ok(inertia::render(
        "Circles/Compare",
        props! {
            "pinned" => circles::pinned(user.id).await?,
            "circles" => circles::summaries(user.id).await?,
            "first" => pair.first,
            "second" => pair.second,
            "compared" => compared,
        },
    ))
}

pub async fn combine(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Combination>,
) -> laravel::Result<Redirect> {
    let Some(first) = form.first else {
        return Err(invalid("first", lang::get!("circles.choose_circle")));
    };
    if form.how != Combine::Copy && form.second.is_none() {
        return Err(invalid("second", lang::get!("circles.choose_circle")));
    }

    answer(
        circles::combine(user.id, form.how, first, form.second, &form.name).await?,
        |id| Redirect::to(format!("/circles/{id}")).with("status", lang::get!("flash.circle_created")),
    )
}
