//! The heartbeat, the batched reading of statuses, the friends' screen and the owner's choices.

use std::collections::HashSet;

use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::presence::{self, Choices, State};
use crate::domain::profiles::{self, Seen};
use crate::domain::{circles, friends, login, sessions};
use crate::models::User;

const PER_PAGE: usize = 30;
/// Friends the screen reads statuses of.
const MAX_FRIENDS: usize = 300;

#[laravel::query]
pub struct Heartbeat {
    /// Seconds since the last input in the sending browser.
    idle: Option<i64>,
}

pub async fn heartbeat(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(sent): Query<Heartbeat>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    if let Some(id) = sessions::current_id(&session) {
        let device = request.cookie(login::DEVICE_COOKIE).unwrap_or_default();
        presence::beat(user.id, &id, &device, sent.idle.unwrap_or_default()).await?;
    }

    Ok(Json(json!({ "ok": true })))
}

#[laravel::query]
pub struct Asked {
    /// Account ids, comma-separated.
    ids: Option<String>,
}

pub async fn status(
    Authenticated(user): Authenticated<User>,
    Query(asked): Query<Asked>,
) -> laravel::Result<Response> {
    let ids: Vec<u64> = asked
        .ids
        .unwrap_or_default()
        .split(',')
        .filter_map(|id| id.parse().ok())
        .take(presence::MAX_ASKED)
        .collect();
    let statuses = presence::statuses(user.id, &ids).await?;

    Ok(Json(json!({ "statuses": statuses }))
        .into_response()
        .with_header("cache-control", "private, no-store"))
}

#[laravel::query]
pub struct Shown {
    state: Option<String>,
    page: Option<u64>,
}

/// Friends by what they let the reader see. Those who show nothing are one group.
pub async fn index(Authenticated(user): Authenticated<User>, Query(shown): Query<Shown>) -> laravel::Result<Page> {
    let ids = friend_ids(user.id).await?;
    let mut people = friends::summaries(user.id, &ids).await?;
    people.sort_by_key(|person| person.name.to_lowercase());
    people.truncate(MAX_FRIENDS);
    let statuses = presence::statuses(user.id, &people.iter().map(|person| person.id).collect::<Vec<_>>()).await?;
    let wanted = shown.state.unwrap_or_default();
    let state_of = |id: u64| statuses.get(&id).map_or(State::Unknown, |status| status.state);
    let key = |state: State| match state {
        State::Online => "online",
        State::Busy => "busy",
        State::Away => "away",
        State::Offline => "offline",
        State::Unknown => "unknown",
    };
    let mut counts = serde_json::Map::new();
    for name in ["online", "busy", "away", "offline", "unknown"] {
        let count = people.iter().filter(|person| key(state_of(person.id)) == name).count();
        counts.insert(name.to_owned(), count.into());
    }
    let total = people.len();
    let more = ids.len() > MAX_FRIENDS;
    let matching: Vec<_> = people
        .into_iter()
        .filter(|person| wanted.is_empty() || key(state_of(person.id)) == wanted)
        .collect();
    let pages = matching.len().div_ceil(PER_PAGE).max(1);
    let page = usize::try_from(shown.page.unwrap_or(1))
        .unwrap_or(1)
        .clamp(1, pages);
    let items: Vec<Value> = matching
        .into_iter()
        .skip((page - 1) * PER_PAGE)
        .take(PER_PAGE)
        .map(|person| json!({ "status": statuses.get(&person.id), "person": person }))
        .collect();
    let address = |page: usize| match wanted.as_str() {
        "online" | "busy" | "away" | "offline" | "unknown" => format!("/friends/presence?state={wanted}&page={page}"),
        _ => format!("/friends/presence?page={page}"),
    };

    Ok(inertia::render(
        "Friends/Presence",
        props! {
            "people" => items,
            "total" => total,
            "more" => more.then_some(MAX_FRIENDS),
            "counts" => counts,
            "filters" => json!({ "state": wanted }),
            "previous" => (page > 1).then(|| address(page - 1)),
            "next" => (page < pages).then(|| address(page + 1)),
        },
    ))
}

async fn friend_ids(user: u64) -> laravel::Result<Vec<u64>> {
    Ok(User::query()
        .filter(friends::ids_condition("users.id", user) & friends::shown_to("users.id", user))
        .order_by(User::id)
        .get()
        .await?
        .iter()
        .map(|friend| friend.id)
        .collect())
}

pub async fn edit(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let row = presence::settings(user.id).await?;
    let current = sessions::current_id(&session);
    let browsers = presence::browsers(user.id).await?;
    let excluded = presence::excluded(user.id).await?;
    let friends = friends::summaries(user.id, &friend_ids(user.id).await?).await?;

    Ok(inertia::render(
        "Settings/Presence",
        props! {
            "settings" => json!({
                "audience": row.as_ref().map_or("only_me", |row| row.audience.as_str()),
                "circles": crate::domain::privacy::lists::allowed(user.id, presence::SUBJECT).await?,
                "scheduleEnabled": row.as_ref().is_some_and(|row| row.schedule_enabled),
                "scheduleDays": row.as_ref().map_or(31, |row| row.schedule_days),
                "scheduleFrom": row.as_ref().map_or(540, |row| row.schedule_from),
                "scheduleTo": row.as_ref().map_or(1080, |row| row.schedule_to),
                // Only hours in force have a zone the owner chose; else the browser's is offered.
                "timezone": row.as_ref().filter(|row| row.schedule_enabled).map(|row| row.timezone.clone()),
            }),
            "manual" => json!({
                "status": row.as_ref().and_then(presence::manual),
                "reason": row.as_ref().filter(|row| presence::manual(row).is_some()).and_then(|row| row.manual_reason.clone()),
                "until": row
                    .as_ref()
                    .filter(|row| presence::manual(row).is_some())
                    .and_then(|row| row.manual_until)
                    .map(|until| until.to_string()),
            }),
            "devices" => browsers
                .into_iter()
                .map(|device| json!({
                    "current": current.as_deref() == Some(device.id.as_str()),
                    "device": device,
                }))
                .collect::<Vec<_>>(),
            "excluded" => friends::summaries(user.id, &excluded).await?,
            "candidates" => friends.into_iter().filter(|friend| !excluded.contains(&friend.id)).collect::<Vec<_>>(),
            "circles" => circles::summaries(user.id).await?,
            "reasons" => presence::REASONS,
            "holds" => presence::HOLDS,
        },
    ))
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

fn saved() -> Redirect {
    Redirect::back().with("status", lang::get!("flash.presence_saved"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Settings {
    #[validate(required)]
    audience: String,
    #[serde(default)]
    circles: Vec<u64>,
    #[serde(default)]
    schedule_enabled: bool,
    #[serde(default)]
    schedule_days: i64,
    #[serde(default)]
    schedule_from: i64,
    #[serde(default)]
    schedule_to: i64,
    #[validate(max_length(64))]
    timezone: Option<String>,
}

pub async fn update(Authenticated(user): Authenticated<User>, Valid(form): Valid<Settings>) -> laravel::Result<Redirect> {
    if !presence::AUDIENCES.contains(&form.audience.as_str()) {
        return Err(invalid("audience", lang::get!("presence.bad_choice")));
    }
    let owned: HashSet<u64> = circles::of(user.id).await?.iter().map(|circle| circle.id).collect();
    if form.circles.iter().any(|circle| !owned.contains(circle)) {
        return Err(invalid("audience", lang::get!("presence.bad_choice")));
    }
    let minutes = 0..24 * 60;
    if !(0..128).contains(&form.schedule_days)
        || !minutes.contains(&form.schedule_from)
        || !minutes.contains(&form.schedule_to)
    {
        return Err(invalid("schedule_from", lang::get!("presence.bad_choice")));
    }
    let timezone = form.timezone.unwrap_or_else(|| "UTC".to_owned());
    if laravel::now().timestamp().in_tz(&timezone).is_err() {
        return Err(invalid("timezone", lang::get!("presence.bad_zone")));
    }
    let choices = Choices {
        audience: form.audience,
        circles: form.circles,
        schedule_enabled: form.schedule_enabled,
        schedule_days: form.schedule_days,
        schedule_from: form.schedule_from,
        schedule_to: form.schedule_to,
        timezone,
    };
    presence::save(user.id, choices).await?;

    Ok(saved())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Manual {
    /// Empty for automatic.
    status: Option<String>,
    reason: Option<String>,
    #[serde(default)]
    minutes: i64,
}

pub async fn manual(Authenticated(user): Authenticated<User>, Valid(form): Valid<Manual>) -> laravel::Result<Redirect> {
    let status = form.status.as_deref().filter(|status| !status.is_empty());
    let reason = form.reason.as_deref().filter(|reason| !reason.is_empty());
    if status.is_some_and(|status| !presence::MANUAL.contains(&status))
        || reason.is_some_and(|reason| !presence::REASONS.contains(&reason))
        || !presence::HOLDS.contains(&form.minutes)
    {
        return Err(invalid("status", lang::get!("presence.bad_choice")));
    }
    presence::set_manual(user.id, status, reason, form.minutes).await?;

    Ok(saved())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Exclusion {
    user: Option<u64>,
    /// Anybody whose card the owner can see, friend or not.
    #[validate(max_length(64))]
    handle: Option<String>,
}

pub async fn store_exclusion(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Exclusion>,
) -> laravel::Result<Redirect> {
    let handle = form
        .handle
        .map(|handle| handle.trim().trim_start_matches('@').to_lowercase())
        .filter(|handle| !handle.is_empty());
    let other = match (handle, form.user) {
        (Some(handle), _) => match profiles::seen_at(&handle, Some(user.id)).await? {
            Some((Seen::Card(_), owner)) => owner,
            _ => return Err(invalid("handle", lang::get!("presence.unknown_handle"))),
        },
        // By number only friends, so that no other account can be probed by counting up.
        (None, Some(other)) if friends::are_friends(user.id, other).await? => other,
        _ => return Err(invalid("user", lang::get!("presence.bad_choice"))),
    };
    presence::exclude(user.id, other).await?;

    Ok(saved())
}

pub async fn destroy_exclusion(
    Authenticated(user): Authenticated<User>,
    Params(other): Params<u64>,
) -> laravel::Result<Redirect> {
    presence::include(user.id, other).await?;

    Ok(saved())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Device {
    #[serde(default)]
    hidden: bool,
}

pub async fn device(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Device>,
) -> laravel::Result<Redirect> {
    if !presence::hide_device(user.id, &id, form.hidden).await? {
        laravel::abort!(404);
    }

    Ok(saved())
}
