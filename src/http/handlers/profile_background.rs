//! The owner's form for the details of their profile: places, study, work and the rest.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::domain::background::{self, Added, Change, Choices, New};
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::onboarding;
use crate::domain::posts::LANGUAGES;
use crate::domain::privacy::center;
use crate::domain::profiles;
use crate::domain::registration::VisibleText;
use crate::models::{OfferedAudience, User};

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let Some(profile) = profiles::find(user.id).await? else {
        laravel::abort!(404);
    };

    Ok(inertia::render(
        "Settings/Background",
        props! {
            "held" => background::held(user.id).await?,
            "choices" => json!({
                "cityAudience": OfferedAudience::shown(&profile.city_audience),
                "educationAudience": OfferedAudience::shown(&profile.education_audience),
                "workAudience": OfferedAudience::shown(&profile.work_audience),
                "professionAudience": OfferedAudience::shown(&profile.profession_audience),
                "languagesAudience": OfferedAudience::shown(&profile.languages_audience),
                "interestsAudience": OfferedAudience::shown(&profile.interests_audience),
                "profession": profile.profession,
                "suggestByProfession": profile.suggest_by_profession,
            }),
            "offeredInterests" => onboarding::offered_interests(),
            "offeredLanguages" => LANGUAGES,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateBackground {
    city_audience: OfferedAudience,
    education_audience: OfferedAudience,
    work_audience: OfferedAudience,
    profession_audience: OfferedAudience,
    languages_audience: OfferedAudience,
    interests_audience: OfferedAudience,
    #[validate(max_length(100), VisibleText, label = "attribute.profession")]
    profession: Option<String>,
    #[serde(default)]
    interests: Vec<String>,
    #[serde(default)]
    suggest_by_profession: bool,
    #[serde(default)]
    confirm_widening: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdateBackground>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let choices = Choices {
        audiences: [
            form.city_audience.into(),
            form.education_audience.into(),
            form.work_audience.into(),
            form.profession_audience.into(),
            form.languages_audience.into(),
            form.interests_audience.into(),
        ],
        profession: form.profession.clone(),
        interests: form.interests.clone(),
        suggest_by_profession: form.suggest_by_profession,
    };

    match background::save(user.id, choices, form.confirm_widening).await? {
        Change::Done => Ok(Redirect::back().with("status", lang::get!("flash.profile_saved"))),
        Change::UnknownInterest => Err(invalid("interests", lang::get!("validation_rule.unknown_interest"))),
        Change::Widens(widening) => Err(invalid("confirm_widening", center::describe(&widening))),
        Change::NoProfile => laravel::abort!(404),
    }
}

async fn added(user: &User, entry: New) -> laravel::Result<Redirect> {
    ensure_can_publish(user)?;

    match background::add(user.id, entry).await? {
        Added::Done => Ok(Redirect::back().with("status", lang::get!("flash.profile_saved"))),
        Added::Backwards => Err(invalid("to_year", lang::get!("background.backwards"))),
        Added::Full => Err(invalid("entry", lang::get!("background.full"))),
        Added::UnknownLanguage => Err(invalid("code", lang::get!("background.unknown_language"))),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewCity {
    #[validate(required, max_length(100), VisibleText, label = "attribute.city")]
    city: String,
    #[validate(max_length(100), VisibleText, label = "attribute.region")]
    region: Option<String>,
    #[validate(max_length(100), VisibleText, label = "attribute.country")]
    country: Option<String>,
    #[validate(between(1900, 2100), label = "attribute.from_year")]
    from_year: Option<i64>,
    #[validate(between(1900, 2100), label = "attribute.to_year")]
    to_year: Option<i64>,
}

pub async fn store_city(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewCity>,
) -> laravel::Result<Redirect> {
    let entry = New::City {
        city: form.city.clone(),
        region: form.region.clone(),
        country: form.country.clone(),
        from_year: form.from_year,
        to_year: form.to_year,
    };

    added(&user, entry).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewStudy {
    #[validate(required, one_of(["school", "university"]), label = "attribute.stage")]
    stage: String,
    #[validate(required, max_length(150), VisibleText, label = "attribute.institution")]
    institution: String,
    #[validate(max_length(150), VisibleText, label = "attribute.faculty")]
    faculty: Option<String>,
    #[validate(between(1900, 2100), label = "attribute.from_year")]
    from_year: Option<i64>,
    #[validate(between(1900, 2100), label = "attribute.to_year")]
    to_year: Option<i64>,
}

pub async fn store_study(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewStudy>,
) -> laravel::Result<Redirect> {
    let entry = New::Study {
        stage: form.stage.clone(),
        institution: form.institution.clone(),
        faculty: form.faculty.clone(),
        from_year: form.from_year,
        to_year: form.to_year,
    };

    added(&user, entry).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewJob {
    #[validate(required, max_length(150), VisibleText, label = "attribute.organization")]
    organization: String,
    #[validate(max_length(100), VisibleText, label = "attribute.job_title")]
    title: Option<String>,
    #[validate(between(1900, 2100), label = "attribute.from_year")]
    from_year: Option<i64>,
    #[validate(between(1900, 2100), label = "attribute.to_year")]
    to_year: Option<i64>,
}

pub async fn store_job(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewJob>,
) -> laravel::Result<Redirect> {
    let entry = New::Job {
        organization: form.organization.clone(),
        title: form.title.clone(),
        from_year: form.from_year,
        to_year: form.to_year,
    };

    added(&user, entry).await
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewLanguage {
    #[validate(required, max_length(8), label = "attribute.language")]
    code: String,
    #[serde(default)]
    native: bool,
}

pub async fn store_language(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<NewLanguage>,
) -> laravel::Result<Redirect> {
    let entry = New::Language {
        code: form.code.clone(),
        native: form.native,
    };

    added(&user, entry).await
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((kind, id)): Params<(String, u64)>,
) -> laravel::Result<Redirect> {
    if !background::remove(user.id, &kind, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.profile_saved")))
}
