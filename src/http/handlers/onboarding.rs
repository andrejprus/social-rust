use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::profiles::{self, Audiences, Finish, Step};
use crate::http::handlers::{handle, pages};
use crate::models::{Audience, User};

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if profiles::find(user.id).await?.is_some() {
        return Ok(redirect!(pages::feed).into_response());
    }
    let draft = profiles::draft(user.id).await?;

    Ok(inertia::render(
        "Onboarding",
        props! {
            "draft" => serde_json::json!({
                "version": draft.version,
                "handle": draft.handle,
                "bio": draft.bio,
                "cardAudience": draft.card_audience,
                "bioAudience": draft.bio_audience,
                "birthDateAudience": draft.birth_date_audience,
                "genderAudience": draft.gender_audience,
            }),
        },
    )
    .into_response())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Draft {
    #[validate(required)]
    version: i64,
    #[transform(lowercase)]
    handle: Option<String>,
    #[validate(max_length(500), label = "attribute.bio")]
    bio: Option<String>,
    card_audience: Option<Audience>,
    bio_audience: Option<Audience>,
    birth_date_audience: Option<Audience>,
    gender_audience: Option<Audience>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(step): Params<String>,
    Valid(form): Valid<Draft>,
) -> laravel::Result<Redirect> {
    let step = match step.as_str() {
        "about" => {
            let handle = form.handle.unwrap_or_default();
            if !profiles::handle_is_well_formed(&handle) {
                return Err(invalid("handle", lang::get!("validation_rule.handle_format")));
            }
            if !profiles::handle_is_free(&handle, user.id).await? {
                return Err(invalid("handle", lang::get!("validation_rule.handle_taken")));
            }
            Step::About { handle, bio: form.bio }
        }
        "privacy" => {
            let (Some(card), Some(bio), Some(birth_date), Some(gender)) = (
                form.card_audience,
                form.bio_audience,
                form.birth_date_audience,
                form.gender_audience,
            ) else {
                return Ok(Redirect::back().with("status", lang::get!("onboarding.incomplete")));
            };
            Step::Privacy(Audiences {
                card,
                bio,
                birth_date,
                gender,
            })
        }
        _ => laravel::abort!(404),
    };

    if !profiles::save_step(user.id, form.version, step).await? {
        return Err(invalid("version", lang::get!("onboarding.stale")));
    }

    Ok(Redirect::back().with("status", lang::get!("onboarding.saved")))
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn finish(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    Ok(match profiles::finish(user).await? {
        Finish::Done => redirect!(pages::feed),
        Finish::NeedsHandle => Redirect::to("/onboarding").with("status", lang::get!("onboarding.incomplete")),
    })
}

pub async fn card(
    auth: laravel::auth::Auth<User>,
    Params(address): Params<String>,
) -> laravel::Result<Response> {
    let visitor = auth.user().await?.map(|user| user.id);
    let Some((card, viewer)) = profiles::card_by_handle(&address.to_lowercase(), visitor).await? else {
        return Ok(handle::former_address(&address, visitor).await?.into_response());
    };

    Ok(inertia::render(
        "Profile",
        props! {
            "card" => card,
            "own" => viewer == profiles::Viewer::Owner,
        },
    )
    .into_response())
}
