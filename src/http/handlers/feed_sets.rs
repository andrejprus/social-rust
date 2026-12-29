//! The reader's own sets. Every one is the signed-in reader's; another's number is not found.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use super::feed::RULES_OFF;
use crate::domain::feed::sets::{self, Draft, Reach, Refused};
use crate::domain::feed::{prefs, rules};
use crate::domain::onboarding;
use crate::domain::posts::LANGUAGES;
use crate::domain::shared::{self, Source};
use crate::models::{FeedSet, User};

pub(super) fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub(super) fn refused(why: Refused) -> laravel::Error {
    let (field, message) = match why {
        Refused::Name => ("name", lang::get!("feedsets.name_invalid", max = sets::NAME_MAX)),
        Refused::Description => (
            "description",
            lang::get!("feedsets.description_invalid", max = sets::DESCRIPTION_MAX),
        ),
        Refused::Cover => ("cover", lang::get!("feed.unknown_setting")),
        Refused::Window => ("window_days", lang::get!("feed.unknown_setting")),
        Refused::TooMany => ("limit", lang::get!("feedsets.too_many")),
        Refused::Source => ("key", lang::get!("feed.unknown_source")),
        Refused::Cycle => ("key", lang::get!("feedsets.cycle", depth = sets::MAX_DEPTH)),
        Refused::Criterion => ("value", lang::get!("feed.unknown_setting")),
        Refused::Group => ("group", lang::get!("feed.unknown_setting")),
        Refused::Hotkey => ("hotkey", lang::get!("feedsets.hotkey_taken")),
        Refused::Until => ("hidden_until", lang::get!("feedsets.until_past")),
    };

    invalid(field, message)
}

pub(super) fn applies(session: &Session) -> bool {
    !session.get::<bool>(RULES_OFF).unwrap_or(false)
}

/// The reader's set with this number, or the answer for one that is not there.
pub(super) async fn found(owner: u64, id: u64) -> laravel::Result<FeedSet> {
    let Some(set) = sets::own(owner, id).await? else {
        laravel::abort!(404);
    };

    Ok(set)
}

/// What the list says of each of the owner's sets.
async fn cards(owner: u64) -> laravel::Result<Vec<Value>> {
    let library = sets::Library::of(owner).await?;
    let mut cards = Vec::new();
    for set in &library.sets {
        cards.push(card(owner, set, &library).await?);
    }

    Ok(cards)
}

async fn card(owner: u64, set: &FeedSet, library: &sets::Library) -> laravel::Result<Value> {
    let today = rules::today(owner).await?;

    Ok(json!({
        "id": set.id,
        "name": set.name,
        "description": set.description,
        "cover": set.cover,
        "hotkey": set.hotkey,
        "onHome": set.on_home,
        "startsHome": set.starts_home,
        "hiddenUntil": set.hidden_until.map(|day| day.to_string()),
        "hidden": sets::out_of_season(set, today),
        "copied": set.forked_from_id.is_some(),
        "sources": library
            .sources
            .iter()
            .filter(|source| source.feed_set_id == set.id && !source.dropped)
            .count(),
    }))
}

pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let owner = user.id;
    let sources = [Source::Own(owner), Source::Graph];
    let cards = shared::remember(owner, "set-cards", &sources, shared::NUMBERS_MINUTES, || cards(owner)).await?;
    let apply = applies(&session);

    Ok(inertia::render(
        "Feed/Sets",
        props! {
            "sets" => cards,
            "covers" => sets::COVERS,
            "windows" => sets::WINDOWS,
            "limit" => sets::MAX_SETS,
            "today" => rules::today(owner).await?.to_string(),
            counts => inertia::defer(async move || sets::new_counts(owner, apply).await).rescue(),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Form {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    cover: String,
    #[serde(default)]
    match_all: bool,
    #[serde(default)]
    window_days: i64,
    #[serde(default)]
    follow_updates: bool,
    #[serde(default)]
    inherit_criteria: bool,
}

impl From<Form> for Draft {
    fn from(form: Form) -> Self {
        Self {
            name: form.name,
            description: form.description,
            cover: form.cover,
            match_all: form.match_all,
            window_days: form.window_days,
            follow_updates: form.follow_updates,
            inherit_criteria: form.inherit_criteria,
        }
    }
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Form>) -> laravel::Result<Redirect> {
    let id = sets::create(user.id, form.into()).await?.map_err(refused)?;

    Ok(Redirect::to(format!("/feed/sets/{id}")).with("status", lang::get!("flash.set_saved")))
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    let owner = user.id;
    let set = found(owner, id).await?;
    let library = sets::Library::of(owner).await?;
    let (sources, criteria) = sets::composition(owner, &library, id).await?;
    let nestable: Vec<Value> = library
        .sets
        .iter()
        .filter(|other| library.may_hold(id, other.id))
        .map(|other| json!({ "id": other.id, "name": other.name }))
        .collect();
    let origin = match sets::origin(owner, &set).await? {
        Some(origin) => Some(json!({
            "name": origin.name,
            "waiting": sets::update_waits(owner, &set).await?,
        })),
        None => None,
    };
    let mut told = card(owner, &set, &library).await?;
    told["matchAll"] = json!(set.match_all);
    told["windowDays"] = json!(set.window_days);
    told["followUpdates"] = json!(set.follow_updates);
    told["inheritCriteria"] = json!(set.inherit_criteria);
    told["shareToken"] = json!(set.share_token);

    Ok(inertia::render(
        "Feed/SetShow",
        props! {
            "set" => told,
            "sources" => sources,
            "criteria" => criteria,
            "authors" => sets::candidates(owner).await?,
            "topics" => onboarding::offered_interests(),
            "nestable" => nestable,
            "origin" => origin,
            "languages" => LANGUAGES,
            "covers" => sets::COVERS,
            "windows" => sets::WINDOWS,
            "groups" => sets::MAX_GROUPS,
            "today" => rules::today(owner).await?.to_string(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Form>,
) -> laravel::Result<Redirect> {
    let Some(done) = sets::change(user.id, id, form.into()).await? else {
        laravel::abort!(404);
    };
    done.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Menu {
    #[serde(default)]
    hotkey: Option<i64>,
    #[serde(default)]
    on_home: bool,
    #[serde(default)]
    starts_home: bool,
    #[serde(default)]
    hidden_until: Option<String>,
}

/// How the set is reached: its key, its place on the home screen and its season.
pub async fn menu(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Menu>,
) -> laravel::Result<Redirect> {
    let reach = Reach {
        hotkey: form.hotkey,
        on_home: form.on_home,
        starts_home: form.starts_home,
        hidden_until: form.hidden_until.unwrap_or_default(),
    };
    let Some(done) = sets::reach(user.id, id, reach).await? else {
        laravel::abort!(404);
    };
    done.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("flash.set_saved")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Listed {
    #[serde(default)]
    sets: Vec<u64>,
}

pub async fn order(Authenticated(user): Authenticated<User>, Valid(form): Valid<Listed>) -> laravel::Result<Redirect> {
    if !sets::reorder(user.id, &form.sets).await? {
        return Err(invalid("sets", lang::get!("feedsets.changed")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.sets_ordered")))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !sets::remove(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::to("/feed/sets").with("status", lang::get!("flash.set_removed")))
}

#[laravel::query]
pub struct Compared {
    a: Option<u64>,
    b: Option<u64>,
    zone: Option<String>,
}

pub async fn compare(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(asked): Query<Compared>,
) -> laravel::Result<Page> {
    let library = sets::Library::of(user.id).await?;
    let choices: Vec<Value> = library
        .sets
        .iter()
        .map(|set| json!({ "id": set.id, "name": set.name }))
        .collect();
    let zone = asked
        .zone
        .filter(|zone| prefs::known_zone(zone))
        .or(prefs::find(user.id).await?.map(|row| row.zone))
        .filter(|zone| !zone.is_empty())
        .unwrap_or_else(|| "UTC".to_owned());
    let comparison = match (asked.a, asked.b) {
        (Some(a), Some(b)) => {
            let Some(found) = sets::compare(user.id, a, b, applies(&session), &zone).await? else {
                laravel::abort!(404);
            };

            Some(found)
        }
        _ => None,
    };

    Ok(inertia::render(
        "Feed/SetCompare",
        props! {
            "sets" => choices,
            "comparison" => comparison,
            "chosen" => json!({ "a": asked.a, "b": asked.b }),
            "days" => sets::COMPARED_DAYS,
        },
    ))
}
