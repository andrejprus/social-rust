//! Starter sets: made by their curator, followed by anybody who can see them.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::domain::circles;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::follows::{self, Followed};
use crate::domain::friends;
use crate::domain::registration::VisibleText;
use crate::domain::starter_sets::{self, Outcome};
use crate::models::User;

const RESULTS: &str = "starter_set_results";

/// How following went for each author of one set, kept for the next page only.
#[derive(Serialize, Deserialize)]
struct Results {
    set: u64,
    authors: Vec<(u64, String)>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SetForm {
    #[validate(required, max_length(80), VisibleText, label = "attribute.set_name")]
    name: String,
    #[validate(required, max_length(300), VisibleText, label = "attribute.set_description")]
    description: String,
    #[serde(default)]
    authors: Vec<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Choice {
    /// Authors of the set not to follow.
    #[serde(default)]
    exclude: Vec<u64>,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

fn answer(outcome: Outcome, done: impl FnOnce(u64) -> Redirect) -> laravel::Result<Redirect> {
    match outcome {
        Outcome::Done(id) => Ok(done(id)),
        Outcome::NotFound => laravel::abort!(404),
        Outcome::NameTaken => Err(invalid("name", lang::get!("sets.name_taken"))),
        Outcome::TooMany => Err(invalid("name", lang::get!("sets.too_many"))),
    }
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "StarterSets/Index",
        props! {
            "own" => starter_sets::own(user.id).await?,
            "others" => starter_sets::others(user.id).await?,
            "candidates" => starter_sets::candidates(user.id).await?,
            "pinned" => circles::pinned(user.id).await?,
        },
    ))
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<SetForm>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let saved = starter_sets::save(user.id, None, &form.name, &form.description, &form.authors).await?;

    answer(saved, |id| {
        Redirect::to(format!("/starter-sets/{id}")).with("status", lang::get!("flash.set_saved"))
    })
}

/// The preview of a set, with how the last following of it went.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(id): Params<u64>,
) -> laravel::Result<Page> {
    let Some(set) = starter_sets::find(user.id, id).await? else {
        laravel::abort!(404);
    };
    let own = set.curator_id == user.id;
    let mut authors = Vec::new();
    for person in starter_sets::authors(user.id, id).await? {
        let state = follows::state(user.id, person.id).await?;
        authors.push(json!({ "person": person, "state": state }));
    }
    let results = session
        .get::<Results>(RESULTS)
        .filter(|results| results.set == id)
        .map(|results| results.authors);
    let results = match results {
        Some(found) => {
            let ids: Vec<u64> = found.iter().map(|(author, _)| *author).collect();
            let people = friends::summaries(user.id, &ids).await?;
            Some(
                found
                    .into_iter()
                    .filter_map(|(author, result)| {
                        let person = people.iter().find(|person| person.id == author)?;
                        Some(json!({ "person": person, "result": result }))
                    })
                    .collect::<Vec<_>>(),
            )
        }
        None => None,
    };

    Ok(inertia::render(
        "StarterSets/Show",
        props! {
            "set" => json!({ "id": set.id, "name": set.name, "description": set.description }),
            "curator" => if own { None } else { friends::summary(user.id, set.curator_id).await? },
            "authors" => authors,
            "candidates" => if own { starter_sets::candidates(user.id).await? } else { Vec::new() },
            "results" => results,
            "pinned" => circles::pinned(user.id).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<SetForm>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let saved = starter_sets::save(user.id, Some(id), &form.name, &form.description, &form.authors).await?;

    answer(saved, |_| {
        Redirect::back().with("status", lang::get!("flash.set_saved"))
    })
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !starter_sets::delete(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::to("/starter-sets").with("status", lang::get!("flash.set_deleted")))
}

pub async fn follow(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(id): Params<u64>,
    Valid(form): Valid<Choice>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let Some(results) = starter_sets::follow(user.id, id, &form.exclude).await? else {
        laravel::abort!(404);
    };
    let authors = results
        .into_iter()
        .map(|(author, result)| {
            let result = match result {
                Followed::Followed => "followed",
                Followed::Requested => "requested",
                Followed::Already => "already",
                Followed::Unavailable => "unavailable",
            };
            (author, result.to_owned())
        })
        .collect();
    session.flash(RESULTS, Results { set: id, authors });

    Ok(Redirect::to(format!("/starter-sets/{id}")))
}
