//! Finding people, and opening a profile address somebody was given.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::discovery::search::{self, Filters, Found};
use crate::domain::discovery::{link, suggest};
use crate::domain::posts::LANGUAGES;
use crate::domain::{circles, navigation, profiles};
use crate::models::User;

/// Longer than anybody types.
const MAX_TEXT: usize = 100;

/// What to look for, taken from the address as it is.
#[laravel::query]
pub struct Chosen {
    q: Option<String>,
    city: Option<String>,
    region: Option<String>,
    institution: Option<String>,
    faculty: Option<String>,
    year_from: Option<String>,
    year_to: Option<String>,
    language: Option<String>,
    circle: Option<String>,
    reach: Option<String>,
    friends: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
    /// The same for the suggestions.
    suggested: Option<String>,
}

impl Chosen {
    fn filters(self) -> Filters {
        let text = |value: Option<String>| value.unwrap_or_default().trim().chars().take(MAX_TEXT).collect();

        Filters {
            q: text(self.q),
            city: text(self.city),
            region: text(self.region),
            institution: text(self.institution),
            faculty: text(self.faculty),
            year_from: text(self.year_from),
            year_to: text(self.year_to),
            language: text(self.language),
            circle: text(self.circle),
            reach: text(self.reach),
            friends: text(self.friends),
        }
    }
}

fn ensure_enabled() -> laravel::Result<()> {
    if !navigation::enabled("people") {
        laravel::abort!(404);
    }

    Ok(())
}

/// Where the session keeps what its suggestions are shuffled by.
const SEED: &str = "people.seed";

fn seed(session: &Session) -> String {
    session.get::<String>(SEED).unwrap_or_else(|| {
        let seed = laravel::str::random(16);
        session.put(SEED, seed.clone());
        seed
    })
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Page> {
    ensure_enabled()?;
    let cursor = chosen.cursor.clone();
    let suggested = chosen.suggested.clone();
    let seed = seed(&session);
    let born = user.birth_date;
    let filters = chosen.filters();
    let (viewer, asked) = (user.id, filters.clone());
    let found = search::count(user.id, &filters).await?;

    Ok(inertia::render(
        "People/Index",
        props! {
            results => inertia::scroll_with(async move || search::page(viewer, &asked, cursor).await)
                .match_on("data.id")
                .rescue(),
            suggestions => inertia::scroll_with(async move || suggest::page(viewer, born, &seed, suggested).await)
                .deferred()
                .match_on("data.id")
                .rescue(),
            "suggestionsPossible" => suggest::possible(born),
            "found" => found,
            "searched" => !filters.is_empty(),
            "latin" => search::latin_variant(&filters.q),
            "filters" => filters,
            "circles" => circles::choices(user.id).await?,
            "languages" => LANGUAGES,
            "handle" => profiles::find(user.id).await?.map(|profile| profile.handle),
        },
    ))
}

/// Asked by the filter panel before the filters are applied.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Found>> {
    ensure_enabled()?;

    Ok(Json(search::count(user.id, &chosen.filters()).await?))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ProfileLink {
    #[validate(required, max_length(300), label = "attribute.address")]
    address: String,
}

pub async fn open(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ProfileLink>,
) -> laravel::Result<Redirect> {
    ensure_enabled()?;

    match link::open(user.id, &form.address).await? {
        Some(handle) => Ok(Redirect::to(format!("/u/{handle}"))),
        None => {
            let mut errors = InvalidInput::new();
            errors.add("address", lang::get!("people.address_unknown"));
            Err(errors.into())
        }
    }
}

/// Shuffles the suggestions of equal standing anew.
pub async fn refresh(Authenticated(_user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    ensure_enabled()?;
    session.put(SEED, laravel::str::random(16));

    Ok(Redirect::back())
}

pub async fn hide(Authenticated(user): Authenticated<User>, Params(other): Params<u64>) -> laravel::Result<Redirect> {
    ensure_enabled()?;
    if !suggest::hide(user.id, other).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back())
}

pub async fn pause(Authenticated(user): Authenticated<User>, Params(other): Params<u64>) -> laravel::Result<Redirect> {
    ensure_enabled()?;
    if !suggest::pause(user.id, other).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back())
}
