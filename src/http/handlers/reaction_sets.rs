//! Designing sets of signs and giving them to posts. Only the designers see these screens;
//! everyone else is told there is nothing here.

use laravel::http::UploadedFile;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use super::posts::invalid;
use crate::domain::onboarding;
use crate::domain::reactions::assets::Refusal;
use crate::domain::reactions::offer::image_address;
use crate::domain::reactions::sets::{self, Description, Refused};
use crate::models::{ReactionSet, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Described {
    #[validate(max_length(60))]
    name: String,
    #[validate(max_length(40))]
    section: Option<String>,
    #[serde(default)]
    post_types: Vec<String>,
    #[serde(default)]
    allows_multiple: bool,
    #[validate(max_length(8))]
    neutral: Option<String>,
    /// Names one attempt at creating, so that a repeated one makes one set.
    #[validate(max_length(40))]
    client_token: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewItem {
    #[validate(max_length(24))]
    label: String,
    #[validate(required, max_kilobytes(1024), label = "attribute.image")]
    image: Option<UploadedFile>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Quick {
    #[serde(default)]
    keys: Vec<String>,
    /// All the signs offered, where their order changed too.
    #[serde(default)]
    order: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Assignment {
    #[validate(required, max_length(10))]
    post_type: String,
    /// The first and last day of a set given for a while, `YYYY-MM-DD`.
    #[validate(max_length(10))]
    from: Option<String>,
    #[validate(max_length(10))]
    until: Option<String>,
}

pub(super) fn designer(user: &User) -> laravel::Result<()> {
    if sets::is_editor(user) {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

pub(super) async fn held(id: u64) -> laravel::Result<ReactionSet> {
    match ReactionSet::find(id).await? {
        Some(set) => Ok(set),
        None => Err(laravel::abort(404)),
    }
}

pub(super) fn refused(refusal: Refused) -> laravel::Error {
    let (field, message) = match refusal {
        Refused::Name => ("name", lang::get!("reaction_sets.bad_name")),
        Refused::Section => ("section", lang::get!("reaction_sets.bad_section")),
        Refused::Kinds => ("post_types", lang::get!("reaction_sets.bad_kinds")),
        Refused::Label => ("label", lang::get!("reaction_sets.bad_label")),
        Refused::Neutral => ("neutral", lang::get!("reaction_sets.bad_neutral")),
        Refused::Published => ("set", lang::get!("reaction_sets.published_fixed")),
        Refused::NotPublished => ("set", lang::get!("reaction_sets.not_published")),
        Refused::Closed => ("image", lang::get!("reaction_sets.closed_refused")),
        Refused::Full => ("image", lang::get!("reaction_sets.full", max = sets::MAX_ITEMS)),
        Refused::Picture(Refusal::NotPng) => ("image", lang::get!("reaction_sets.not_png")),
        Refused::Picture(Refusal::Animated) => ("image", lang::get!("reaction_sets.animated")),
        Refused::Picture(Refusal::TooLarge) => ("image", lang::get!("reaction_sets.too_large")),
        Refused::Picture(Refusal::Dimensions) => ("image", lang::get!("reaction_sets.bad_dimensions")),
        Refused::Picture(Refusal::Empty) => ("image", lang::get!("reaction_sets.empty_picture")),
        Refused::Picture(Refusal::Margins) => ("image", lang::get!("reaction_sets.wide_margins")),
        Refused::Repeated => ("image", lang::get!("reaction_sets.repeated")),
        Refused::Alike => ("image", lang::get!("reaction_sets.alike")),
        Refused::TooFew => ("set", lang::get!("reaction_sets.too_few")),
        Refused::LastSign => ("sign", lang::get!("reaction_sets.last_sign")),
        Refused::Quick => ("keys", lang::get!("reaction_sets.bad_quick", max = sets::MAX_QUICK)),
        Refused::Window => ("until", lang::get!("reaction_sets.bad_window")),
        Refused::Kind => ("post_type", lang::get!("reaction_sets.bad_kind")),
    };

    invalid(field, message)
}

fn description(form: &Described) -> Description {
    Description {
        name: form.name.clone(),
        section: form.section.clone().unwrap_or_default(),
        post_types: form.post_types.clone(),
        allows_multiple: form.allows_multiple,
    }
}

fn card(set: &ReactionSet) -> Value {
    json!({
        "id": set.id,
        "version": set.version,
        "name": set.name,
        "section": set.section,
        "postTypes": sets::kinds(set),
        "multiple": set.allows_multiple,
        "neutral": set.neutral_key,
        "published": set.published_at.is_some(),
        "closed": set.closed_at.is_some(),
    })
}

fn day(at: Timestamp) -> String {
    TimeZone::UTC.to_datetime(at).date().to_string()
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    designer(&user)?;
    let all: Vec<ReactionSet> = ReactionSet::query()
        .order_by(ReactionSet::id.desc())
        .get()
        .await?
        .into_iter()
        .collect();
    let latest: Vec<Value> = all
        .iter()
        .filter(|set| {
            !all.iter()
                .any(|other| other.key == set.key && other.version > set.version)
        })
        .map(card)
        .collect();

    Ok(inertia::render(
        "ReactionSets/Index",
        props! {
            "sets" => latest,
            "topics" => onboarding::offered_interests(),
            "kinds" => sets::KINDS,
        },
    )
    .into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Described>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    let request = form
        .client_token
        .clone()
        .filter(|token| !token.is_empty())
        .unwrap_or_else(|| laravel::str::random(16));
    let id = sets::create(user.id, &description(&form), &request)
        .await?
        .map_err(refused)?;

    Ok(Redirect::to(format!("/reaction-sets/{id}")).with("status", lang::get!("reaction_sets.created")))
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Response> {
    designer(&user)?;
    let set = held(id).await?;
    let items: Vec<Value> = sets::items(set.id)
        .await?
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "key": item.key,
                "label": item.label,
                "image": image_address(item.id),
                "warnings": item.warnings.split(',').filter(|warning| !warning.is_empty()).collect::<Vec<_>>(),
                "retired": item.retired_at.is_some(),
                "quick": item.quick_position,
            })
        })
        .collect();
    let versions = sets::versions(&set.key).await?;
    let assignments: Vec<Value> = sets::assignments(&set.key)
        .await?
        .iter()
        .map(|row| {
            let version = versions
                .iter()
                .find(|version| version.id == row.set_id)
                .map_or(0, |version| version.version);

            json!({
                "id": row.id,
                "version": version,
                "postType": row.post_type,
                "section": row.section,
                "from": day(row.starts_at),
                // The end is the start of the day after the last one.
                "until": row.ends_at.map(|ends| day(ends - 1.hours())),
            })
        })
        .collect();
    let (older, total) = sets::on_older(user.id, &set).await?;
    let older: Vec<Value> = older
        .iter()
        .map(|(post, version)| {
            json!({
                "id": post.public_id,
                "excerpt": post.plain_text.chars().take(80).collect::<String>(),
                "kind": sets::kind_of(post),
                "version": version,
            })
        })
        .collect();

    Ok(inertia::render(
        "ReactionSets/Show",
        props! {
            "set" => card(&set),
            "items" => items,
            "versions" => versions
                .iter()
                .map(|version| json!({
                    "id": version.id,
                    "version": version.version,
                    "published": version.published_at.is_some(),
                }))
                .collect::<Vec<_>>(),
            "assignments" => assignments,
            "older" => json!({ "posts": older, "total": total }),
            "topics" => onboarding::offered_interests(),
            "kinds" => sets::KINDS,
            "limits" => json!({ "items": sets::MAX_ITEMS, "quick": sets::MAX_QUICK }),
        },
    )
    .into_response())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Described>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    let mut set = held(id).await?;
    sets::describe(&mut set, &description(&form), form.neutral.as_deref())
        .await?
        .map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("reaction_sets.saved")))
}

pub async fn store_item(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<NewItem>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    let set = held(id).await?;
    let Some(image) = &form.image else {
        return Err(refused(Refused::Picture(Refusal::Empty)));
    };
    let bytes = image.bytes().await?.to_vec();
    sets::add_item(&set, &form.label, bytes).await?.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("reaction_sets.item_added")))
}

pub async fn publish(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    designer(&user)?;
    let mut set = held(id).await?;
    sets::publish(&mut set).await?.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("reaction_sets.published")))
}

pub async fn store_version(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    let set = held(id).await?;
    let next = sets::new_version(user.id, &set).await?.map_err(refused)?;

    Ok(Redirect::to(format!("/reaction-sets/{next}")))
}

pub async fn close(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    designer(&user)?;
    sets::close(&held(id).await?).await?;

    Ok(Redirect::back().with("status", lang::get!("reaction_sets.now_closed")))
}

pub async fn quick(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Quick>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    let set = held(id).await?;
    sets::arrange(&set, &form.keys, &form.order).await?.map_err(refused)?;

    Ok(Redirect::back())
}

pub async fn assign(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Assignment>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    let set = held(id).await?;
    let written = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|day| !day.is_empty())
            .map(str::to_owned)
    };
    let days = match (written(&form.from), written(&form.until)) {
        (None, None) => None,
        (Some(from), Some(until)) => match (from.parse::<Date>(), until.parse::<Date>()) {
            (Ok(from), Ok(until)) => Some((from, until)),
            _ => return Err(refused(Refused::Window)),
        },
        _ => return Err(refused(Refused::Window)),
    };
    sets::assign(user.id, &set, &form.post_type, days)
        .await?
        .map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("reaction_sets.assigned")))
}

pub async fn unassign(
    Authenticated(user): Authenticated<User>,
    Params((id, assignment)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    designer(&user)?;
    sets::unassign(&held(id).await?, assignment).await?;

    Ok(Redirect::back().with("status", lang::get!("reaction_sets.unassigned")))
}
