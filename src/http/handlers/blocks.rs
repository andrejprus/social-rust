//! Blocking somebody from their profile or by handle, and the list of what one restricted.

use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::blocking::{
    self, Candidate, Duration, Extension, Filters, Found, Lift, NewBlock, Outcome, QUIET_AVAILABLE, Target,
};
use crate::models::{BlockMode, User};

/// What to show of the list. Anything typed into the address is taken as it is, and a value
/// nobody offers matches nothing.
#[laravel::query]
pub struct Chosen {
    mode: Option<String>,
    term: Option<String>,
    from: Option<String>,
    to: Option<String>,
    zone: Option<String>,
}

impl Chosen {
    fn filters(self) -> Filters {
        Filters {
            mode: self.mode.unwrap_or_default(),
            term: self.term.unwrap_or_default(),
            from: self.from.unwrap_or_default(),
            to: self.to.unwrap_or_default(),
            zone: self.zone.unwrap_or_default(),
        }
    }
}

#[laravel::query]
pub struct Lookup {
    #[serde(default)]
    handle: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreBlock {
    /// Set when the block was asked for on their profile, else `handle`.
    user: Option<u64>,
    #[validate(max_length(100), label = "attribute.handle")]
    handle: Option<String>,
    mode: Option<BlockMode>,
    duration: Option<Duration>,
    #[validate(max_length(500), label = "attribute.reason")]
    reason: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateBlock {
    duration: Duration,
    version: i64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DestroyBlock {
    #[serde(default)]
    confirmed: bool,
    /// Sent from the profile of the blocked person.
    #[serde(default)]
    from_profile: bool,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// The profile address of somebody the visitor blocked: their name as it was, and a way out.
pub fn stub(block_id: u64, name: String) -> Page {
    inertia::render(
        "Profile",
        props! {
            "card" => None::<()>,
            "blocked" => json!({ "id": block_id, "name": name }),
            "own" => false,
        },
    )
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let filters = chosen.filters();
    let blocks = blocking::list(user.id, &filters).await?;
    let total = blocking::cached_count(user.id, &Filters::default()).await?;

    Ok(inertia::render(
        "Safety/List",
        props! {
            "blocks" => blocks,
            "filters" => filters,
            "total" => total,
            "quietAvailable" => QUIET_AVAILABLE,
        },
    ))
}

/// Asked by the filter panel before the filters are applied.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    let count = blocking::cached_count(user.id, &chosen.filters()).await?;

    Ok(Json(json!({ "count": count })))
}

/// What is about to happen, shown before it does. `id` only when it came from a profile.
fn form(person: &Candidate, id: Option<u64>, handle: Option<String>) -> Page {
    inertia::render(
        "Safety/Block",
        props! {
            "person" => json!({ "id": id, "handle": handle, "name": person.label }),
            "quietAvailable" => QUIET_AVAILABLE,
            // Filled by the groups module.
            "sharedGroups" => Vec::<String>::new(),
        },
    )
}

/// Back to the list with what was wrong. It is named, never "back": opened by hand, the
/// address before this one can be this one.
fn refused(field: &str, message: String) -> Response {
    let mut errors = InvalidInput::new();
    errors.add(field, message);

    Redirect::to("/settings/blocks").with_errors(errors).into_response()
}

pub async fn create(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Response> {
    Ok(match blocking::find(user.id, Target::Id(id)).await? {
        Found::Person(person) => form(&person, Some(person.id), None).into_response(),
        Found::Unknown => laravel::abort!(404),
        Found::Yourself => refused("handle", lang::get!("block.yourself")),
    })
}

pub async fn create_by_handle(
    Authenticated(user): Authenticated<User>,
    Query(lookup): Query<Lookup>,
) -> laravel::Result<Response> {
    Ok(match blocking::find(user.id, Target::Handle(&lookup.handle)).await? {
        Found::Person(person) => form(&person, None, Some(lookup.handle)).into_response(),
        Found::Unknown => refused("handle", lang::get!("privacy.unknown_handle")),
        Found::Yourself => refused("handle", lang::get!("block.yourself")),
    })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    Valid(form): Valid<StoreBlock>,
) -> laravel::Result<Redirect> {
    let mode = form.mode.unwrap_or(BlockMode::Block);
    if mode == BlockMode::Quiet && !QUIET_AVAILABLE {
        return Err(invalid("mode", lang::get!("block.quiet_unavailable")));
    }
    let new = NewBlock {
        mode,
        duration: form.duration.unwrap_or(Duration::Permanent),
        reason: form.reason,
    };
    let handle = form.handle.unwrap_or_default();
    let (target, field) = match form.user {
        Some(id) => (Target::Id(id), "user"),
        None => (Target::Handle(&handle), "handle"),
    };

    match blocking::block(user.id, target, new).await? {
        Outcome::Done => {
            // Going back must not show what was seen of them before.
            inertia.clear_history();
            let status = match mode {
                BlockMode::Block => lang::get!("flash.block_added"),
                BlockMode::Quiet => lang::get!("flash.block_quiet"),
            };
            Ok(Redirect::to("/settings/blocks").with("status", status))
        }
        Outcome::Unknown if form.user.is_some() => laravel::abort!(404),
        Outcome::Unknown => Err(invalid(field, lang::get!("privacy.unknown_handle"))),
        Outcome::Yourself => Err(invalid(field, lang::get!("block.yourself"))),
        Outcome::UnblockFirst => Err(invalid("mode", lang::get!("block.unblock_first"))),
    }
}

/// Adds time to a temporary restriction. A row of somebody else is not found.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<UpdateBlock>,
) -> laravel::Result<Redirect> {
    match blocking::extend(user.id, id, form.duration, form.version).await? {
        Extension::Done => Ok(Redirect::back().with("status", lang::get!("flash.block_extended"))),
        Extension::NotFound => laravel::abort!(404),
        Extension::Stale => Err(invalid("version", lang::get!("block.stale"))),
        Extension::Ended => Err(invalid("version", lang::get!("block.ended"))),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<DestroyBlock>,
) -> laravel::Result<Redirect> {
    let lifted = blocking::lift(user.id, id, form.confirmed).await?;
    // The page behind that profile may not be open to them: they hide their card, or block
    // back. So from there it is the list, and the list keeps its filters and page.
    let next = || {
        if form.from_profile {
            Redirect::to("/settings/blocks")
        } else {
            Redirect::back()
        }
    };

    match lifted {
        Lift::Done => Ok(next().with("status", lang::get!("flash.block_lifted"))),
        // Sent twice, or run out meanwhile.
        Lift::Ended => Ok(next()),
        Lift::NotFound => laravel::abort!(404),
        Lift::NeedsConfirmation => Err(invalid("confirmed", lang::get!("block.confirm_required"))),
    }
}
