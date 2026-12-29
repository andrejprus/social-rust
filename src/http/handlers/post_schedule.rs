//! Publishing later: the author's queue, choosing and moving a time, sending a post out early
//! and holding the queue.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

use super::posts::{choice_error, content_error, invalid, widening_error};
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::posts::schedule::{self, Fold, Hold, Moment, Released, Scheduled};
use crate::domain::posts::{self, list};
use crate::models::User;

/// The date, time of day and zone a form names, as far as they can be read.
fn parts(date: &str, time: &str) -> Option<(civil::Date, civil::Time)> {
    let well_formed = date.len() == 10 && time.len() == 5;

    well_formed.then_some(())?;

    Some((date.parse().ok()?, time.parse().ok()?))
}

fn fold_of(fold: Option<&str>) -> Option<Fold> {
    match fold {
        Some("earlier") => Some(Fold::Earlier),
        Some("later") => Some(Fold::Later),
        _ => None,
    }
}

/// The moment a form means, or what to tell its author about it.
pub(super) fn chosen(date: &str, time: &str, zone: &str, fold: Option<&str>) -> laravel::Result<Timestamp> {
    let Some((date, time)) = parts(date, time) else {
        return Err(invalid("time", lang::get!("schedule.bad_time")));
    };
    match schedule::moment(date, time, zone, fold_of(fold)) {
        Moment::At(at) => Ok(at),
        Moment::Twice(..) => Err(invalid("fold", lang::get!("schedule.twice"))),
        Moment::Never => Err(invalid("time", lang::get!("schedule.never"))),
        Moment::UnknownZone => Err(invalid("zone", lang::get!("schedule.unknown_zone"))),
    }
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Posts/Scheduled",
        props! {
            "queue" => schedule::queue(user.id).await?,
            "paused" => schedule::paused(user.id).await?,
        },
    ))
}

#[laravel::query]
pub struct CheckQuery {
    date: Option<String>,
    time: Option<String>,
    zone: Option<String>,
    fold: Option<String>,
    /// The post being moved, which is no neighbour of itself.
    post: Option<String>,
}

/// What a chosen time means, before it is sent: whether it comes twice or never, which posts
/// stand near it and the next time none does.
pub async fn check(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<CheckQuery>,
) -> laravel::Result<Json<Value>> {
    let zone = query.zone.unwrap_or_default();
    let Some((date, time)) = parts(
        query.date.as_deref().unwrap_or_default(),
        query.time.as_deref().unwrap_or_default(),
    ) else {
        return Ok(Json(json!({ "problem": "bad_time" })));
    };
    let at = match schedule::moment(date, time, &zone, fold_of(query.fold.as_deref())) {
        Moment::At(at) => at,
        Moment::Twice(earlier, later) => {
            return Ok(Json(
                json!({ "problem": "twice", "offsets": { "earlier": earlier, "later": later } }),
            ));
        }
        Moment::Never => return Ok(Json(json!({ "problem": "never" }))),
        Moment::UnknownZone => return Ok(Json(json!({ "problem": "unknown_zone" }))),
    };
    let own = match query.post.as_deref() {
        Some(id) => posts::owned(user.id, id).await?.map(|post| post.id),
        None => None,
    };
    let past = at <= laravel::now().timestamp();
    let near: Vec<Value> = schedule::neighbours(user.id, at, own)
        .await?
        .iter()
        .map(
            |post| json!({ "id": post.public_id, "excerpt": list::excerpt(&post.plain_text), "at": post.scheduled_at }),
        )
        .collect();
    let free = schedule::free_slot(user.id, at, own).await?;
    let suggestion = (free != at)
        .then(|| schedule::local(free, &zone))
        .flatten()
        .map(|(date, time)| json!({ "date": date, "time": time }));

    Ok(Json(json!({
        "at": at,
        "problem": past.then_some("past"),
        "neighbours": near,
        "suggestion": suggestion,
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Plan {
    version: i64,
    #[validate(required, max_length(10))]
    date: String,
    #[validate(required, max_length(5))]
    time: String,
    #[validate(required, max_length(64))]
    zone: String,
    #[validate(max_length(8))]
    fold: Option<String>,
    #[serde(default)]
    confirm_widening: bool,
}

/// Schedules a draft, or moves a scheduled post.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Plan>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let at = chosen(&form.date, &form.time, &form.zone, form.fold.as_deref())?;
    let done = schedule::schedule(user.id, &id, form.version, at, &form.zone, form.confirm_widening).await?;
    match done {
        Scheduled::Done(near) => {
            let message = if near > 0 {
                lang::get!("flash.post_scheduled_near", count = near)
            } else {
                lang::get!("flash.post_scheduled")
            };
            Ok(Redirect::to("/posts/scheduled").with("status", message))
        }
        Scheduled::NotFound => laravel::abort!(404),
        Scheduled::Stale => Err(invalid("version", lang::get!("posts.stale"))),
        Scheduled::Past => Err(invalid("time", lang::get!("schedule.past"))),
        Scheduled::TooFar => Err(invalid("date", lang::get!("schedule.too_far"))),
        Scheduled::AfterEnd => Err(invalid("date", lang::get!("expiry.before_publication"))),
        Scheduled::Content(error) => Err(content_error(error)),
        Scheduled::Audience(error) => Err(choice_error(error)),
        Scheduled::Media => Err(invalid("blocks", lang::get!("posts.picture_unusable"))),
        Scheduled::Widens(reach) => Err(widening_error(reach)),
        Scheduled::Published => Err(invalid("version", lang::get!("posts.already_published"))),
    }
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    if !schedule::unschedule(user.id, &id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.post_unscheduled")))
}

fn held(hold: Hold) -> String {
    match hold {
        Hold::Author => lang::get!("schedule.problem_author"),
        Hold::Content => lang::get!("schedule.problem_content"),
        Hold::Media => lang::get!("schedule.problem_media"),
        Hold::Audience => lang::get!("schedule.problem_audience"),
        Hold::Coauthor => lang::get!("schedule.problem_coauthor"),
        Hold::Ended => lang::get!("schedule.problem_ended"),
    }
}

/// Sends a scheduled post out before its time.
pub async fn store_publication(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    match schedule::release(user.id, &id).await? {
        Released::Done => Ok(Redirect::to(format!("/posts/{id}")).with("status", lang::get!("flash.post_published"))),
        Released::NotFound => laravel::abort!(404),
        Released::Held(hold) => Err(invalid("publication", held(hold))),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Shift {
    #[serde(default)]
    ids: Vec<String>,
    minutes: i64,
}

pub async fn shift(Authenticated(user): Authenticated<User>, Valid(form): Valid<Shift>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !schedule::shift(user.id, &form.ids, form.minutes).await? {
        return Err(invalid("minutes", lang::get!("schedule.shift_refused")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.posts_shifted")))
}

pub async fn pause(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    schedule::pause(user.id, true).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.queue_paused")))
}

pub async fn resume(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    schedule::pause(user.id, false).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.queue_resumed")))
}
