//! The screen of how one is told: the hours, the channels of each topic and the presets.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::config::notifications::NotificationsConfig;
use crate::domain::friends::list;
use crate::domain::login as sign_in;
use crate::domain::notifications::manage;
use crate::domain::notifications::preferences::Channels;
use crate::domain::notifications::push;
use crate::domain::notifications::schedule::{self, Who};
use crate::domain::notifications::settings::{self, Settings};
use crate::models::User;

const SCOPES: [&str; 2] = ["direct", "thread"];
const CIRCLES: [&str; 3] = ["none", "close", "work"];
const LIMITS: std::ops::RangeInclusive<i64> = 1..=100;
/// The last minute of a day.
const LAST_MINUTE: i64 = 24 * 60 - 1;

#[laravel::input]
#[validate(authenticated)]
pub struct Timing {
    reply_scope: Option<String>,
    priority_circle: Option<String>,
    hourly_limit: Option<i64>,
    timezone: Option<String>,
    #[serde(default)]
    quiet_enabled: bool,
    quiet_start: Option<i64>,
    quiet_end: Option<i64>,
    weekend_quiet_start: Option<i64>,
    weekend_quiet_end: Option<i64>,
    #[serde(default)]
    work_enabled: bool,
    work_start: Option<i64>,
    work_end: Option<i64>,
    work_quiet_start: Option<i64>,
    work_quiet_end: Option<i64>,
    #[serde(default)]
    close_bypasses_quiet: bool,
    #[serde(default)]
    active_only: bool,
    vacation_until: Option<Date>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Switches {
    #[validate(required, label = "attribute.topic")]
    topic: Option<String>,
    #[serde(default)]
    in_app: bool,
    #[serde(default)]
    email: bool,
    #[serde(default)]
    push_desktop: bool,
    #[serde(default)]
    push_mobile: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Preset {
    #[validate(required, label = "attribute.preset")]
    preset: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Noise {
    #[validate(required, label = "attribute.topic")]
    topic: Option<String>,
    #[serde(default)]
    mute: bool,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn edit(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let config = laravel::config().section::<NotificationsConfig>().clone();
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    let held = settings::of(user.id).await?;
    let now = laravel::now().timestamp();
    let next = schedule::next_allowed(&held, now, Who::default());
    let owner = user.id;

    Ok(inertia::render(
        "Settings/Notifications",
        props! {
            "matrix" => manage::matrix(&user).await?,
            // Absent when nothing holds an alert back now.
            "heldUntil" => (next > now).then_some(next),
            "settings" => held,
            "rules" => manage::rules(user.id).await?,
            "contacts" => manage::contacts(user.id).await?,
            choices => inertia::defer(async move || list::choices(owner).await).rescue(),
            "noisy" => manage::noisy(user.id).await?,
            "outbound" => json!({ "email": config.mail, "push": config.push_active() }),
            "push" => json!({
                "offered": config.push_offered(),
                "publicKey": config.push_public_key,
                "registrations": push::list(user.id, device.as_deref()).await?,
            }),
        },
    ))
}

pub async fn update(Authenticated(user): Authenticated<User>, Valid(form): Valid<Timing>) -> laravel::Result<Redirect> {
    let held = settings::of(user.id).await?;
    let minute = |field: &str, value: Option<i64>, kept: i64| match value {
        None => Ok(kept),
        Some(value) if (0..=LAST_MINUTE).contains(&value) => Ok(value),
        Some(_) => Err(invalid(field, lang::get!("notification.bad_time"))),
    };
    let one_of = |field: &str, value: Option<String>, known: &[&str], kept: String| match value {
        None => Ok(kept),
        Some(value) if known.contains(&value.as_str()) => Ok(value),
        Some(_) => Err(invalid(field, lang::get!("notification.bad_choice"))),
    };
    let timezone = match form.timezone {
        None => held.timezone.clone(),
        Some(zone) if laravel::now().timestamp().in_tz(&zone).is_ok() => zone,
        Some(_) => return Err(invalid("timezone", lang::get!("notification.bad_zone"))),
    };
    let hourly_limit = match form.hourly_limit {
        None => held.hourly_limit,
        Some(limit) if LIMITS.contains(&limit) => limit,
        Some(_) => return Err(invalid("hourly_limit", lang::get!("notification.bad_choice"))),
    };
    let today = laravel::now().timestamp().in_tz(&timezone)?.date();
    // A holiday that is over stays as it was; a new one has to be ahead.
    if form
        .vacation_until
        .is_some_and(|last| last < today && Some(last) != held.vacation_until)
    {
        return Err(invalid("vacation_until", lang::get!("notification.bad_vacation")));
    }
    let next = Settings {
        reply_scope: one_of("reply_scope", form.reply_scope, &SCOPES, held.reply_scope)?,
        priority_circle: one_of("priority_circle", form.priority_circle, &CIRCLES, held.priority_circle)?,
        hourly_limit,
        quiet_enabled: form.quiet_enabled,
        quiet_start: minute("quiet_start", form.quiet_start, held.quiet_start)?,
        quiet_end: minute("quiet_end", form.quiet_end, held.quiet_end)?,
        weekend_quiet_start: minute(
            "weekend_quiet_start",
            form.weekend_quiet_start,
            held.weekend_quiet_start,
        )?,
        weekend_quiet_end: minute("weekend_quiet_end", form.weekend_quiet_end, held.weekend_quiet_end)?,
        work_enabled: form.work_enabled,
        work_start: minute("work_start", form.work_start, held.work_start)?,
        work_end: minute("work_end", form.work_end, held.work_end)?,
        work_quiet_start: minute("work_quiet_start", form.work_quiet_start, held.work_quiet_start)?,
        work_quiet_end: minute("work_quiet_end", form.work_quiet_end, held.work_quiet_end)?,
        close_bypasses_quiet: form.close_bypasses_quiet,
        active_only: form.active_only,
        vacation_until: form.vacation_until,
        timezone,
        preset: held.preset,
        noise_dismissed_at: held.noise_dismissed_at,
    };
    settings::save(user.id, next).await?;

    Ok(Redirect::back().with("status", lang::get!("notification.saved")))
}

pub async fn matrix(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<Switches>,
) -> laravel::Result<Redirect> {
    let wanted = Channels {
        in_app: form.in_app,
        email: form.email,
        push_desktop: form.push_desktop,
        push_mobile: form.push_mobile,
    };
    if !manage::choose(&mut user, form.topic.as_deref().unwrap_or_default(), wanted).await? {
        return Err(invalid("topic", lang::get!("notification.bad_choice")));
    }

    Ok(Redirect::back())
}

pub async fn preset(Authenticated(user): Authenticated<User>, Valid(form): Valid<Preset>) -> laravel::Result<Redirect> {
    if !manage::apply(user.id, form.preset.as_deref().unwrap_or_default()).await? {
        return Err(invalid("preset", lang::get!("notification.bad_choice")));
    }

    Ok(Redirect::back().with("status", lang::get!("notification.saved")))
}

pub async fn noise(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<Noise>,
) -> laravel::Result<Redirect> {
    if !manage::answer_noise(&mut user, form.topic.as_deref().unwrap_or_default(), form.mute).await? {
        return Err(invalid("topic", lang::get!("notification.bad_choice")));
    }

    Ok(Redirect::back().with("status", lang::get!("notification.saved")))
}
