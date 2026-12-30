//! The privacy screen: limited mode, who sees each part of the profile, and who is kept out.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::domain::posts::bulk;
use crate::domain::privacy::center::{self, Outcome, RuleRow};
use crate::domain::privacy::policy;
use crate::domain::privacy::profile::ProfilePart;
use crate::domain::profiles;
use crate::models::{Audience, User};

/// What to show of the list. A value nobody offers matches nothing rather than everything.
#[laravel::query]
pub struct Filters {
    object: Option<String>,
    access: Option<String>,
    exclusions: Option<String>,
}

#[derive(Serialize)]
struct Chosen {
    object: String,
    access: String,
    exclusions: String,
}

impl Chosen {
    fn matches(&self, row: &RuleRow) -> bool {
        let is = |wanted: &str, value: &str| wanted.is_empty() || wanted == value;
        let access = serde_json::to_value(row.audience).unwrap_or_default();

        is(&self.object, row.part)
            && is(&self.access, access.as_str().unwrap_or_default())
            && match self.exclusions.as_str() {
                "" => true,
                "with" => row.excluded > 0,
                "without" => row.excluded == 0,
                _ => false,
            }
    }
}

#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    rule: RuleRow,
    matches: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePrivacy {
    limited_mode: bool,
    /// The owner has seen who gains access and agrees.
    #[serde(default)]
    confirm_widening: bool,
}

pub(super) fn widening_error(message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("confirm_widening", message);
    errors.into()
}

pub async fn edit(Authenticated(user): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let Some(profile) = profiles::find(user.id).await? else {
        laravel::abort!(404);
    };
    let owner = user.id;
    let chosen = Chosen {
        object: filters.object.unwrap_or_default(),
        access: filters.access.unwrap_or_default(),
        exclusions: filters.exclusions.unwrap_or_default(),
    };
    let rows: Vec<Row> = center::rules(user.id, &profile)
        .await?
        .into_iter()
        .map(|rule| Row {
            matches: chosen.matches(&rule),
            rule,
        })
        .collect();
    let parts: Vec<ProfilePart> = ProfilePart::ALL
        .into_iter()
        .zip(&rows)
        .filter_map(|(part, row)| row.matches.then_some(part))
        .collect();
    let limited = policy::settings(user.id)
        .await?
        .is_some_and(|settings| settings.limited_mode);

    Ok(inertia::render(
        "Settings/PrivacyCenter",
        props! {
            "limitedMode" => limited,
            "rules" => rows,
            // Below the rules and read row by row, so the screen does not wait for it.
            exceptions => inertia::defer(async move || center::exceptions(owner, &parts).await).rescue(),
            "filters" => chosen,
            "postDefaults" => center::post_defaults(user.id).await?,
            "mentions" => center::mentions(user.id).await?,
            "bulk" => bulk::latest(user.id).await?.map(|change| serde_json::json!({
                "audience": change.audience,
                "status": change.status,
                "matched": change.matched,
                "changed": change.changed,
                "at": change.created_at,
            })),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdatePrivacy>,
) -> laravel::Result<Redirect> {
    match center::set_limited_mode(user.id, form.limited_mode, form.confirm_widening).await? {
        Outcome::Done => Ok(Redirect::back().with("status", lang::get!("flash.privacy_saved"))),
        Outcome::NotFound => laravel::abort!(404),
        Outcome::Widens(widening) => Err(widening_error(center::describe(&widening))),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct MentionPolicy {
    audience: String,
    #[serde(default)]
    review: bool,
}

/// Who may mention the signed-in person, and whether public mentions wait for them.
pub async fn mentions(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<MentionPolicy>,
) -> laravel::Result<Redirect> {
    let Some(audience) =
        Audience::parse(&form.audience).filter(|audience| center::MENTION_AUDIENCES.contains(audience))
    else {
        let mut errors = InvalidInput::new();
        errors.add("audience", lang::get!("posts.unknown_audience"));
        return Err(errors.into());
    };
    center::set_mentions(user.id, audience, form.review).await?;

    Ok(Redirect::to("/settings/privacy").with("status", lang::get!("flash.privacy_saved")))
}
