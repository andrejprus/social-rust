//! The "name and address" settings screen.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::config::handles::HandleConfig;
use crate::domain::names::{self, LatinText, Name, NoControls, OneAlphabet};
use crate::domain::registration::VisibleText;
use crate::domain::{handles, profiles};
use crate::models::{NameOrder, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateName {
    #[validate(
        required,
        max_length(100),
        VisibleText,
        OneAlphabet,
        NoControls,
        label = "attribute.first_name"
    )]
    first_name: String,
    #[validate(max_length(100), VisibleText, OneAlphabet, NoControls, label = "attribute.last_name")]
    last_name: Option<String>,
    #[validate(max_length(200), VisibleText, LatinText, label = "attribute.latin_name")]
    latin_name: Option<String>,
    #[validate(max_length(200), VisibleText, label = "attribute.pronunciation")]
    pronunciation: Option<String>,
    name_order: NameOrder,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let Some(profile) = profiles::find(user.id).await? else {
        laravel::abort!(404);
    };
    let permanent_url = handles::permanent_url(user.id);
    let qr = qrcode::QrCode::new(&permanent_url)
        .map_err(|error| laravel::Error::msg(error.to_string()))?
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(192, 192)
        .build();
    let history = handles::history(user.id)
        .await?
        .into_iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "handle": entry.handle,
                "reservedUntil": entry.reserved_until.map(|time| time.to_string()),
                "redirectUntil": entry
                    .redirect_until
                    .filter(|time| *time > laravel::now().timestamp())
                    .map(|time| time.to_string()),
            })
        })
        .collect::<Vec<_>>();
    let disputes = handles::disputes(user.id)
        .await?
        .into_iter()
        .map(|dispute| json!({ "handle": dispute.handle, "brand": dispute.brand }))
        .collect::<Vec<_>>();
    let config = laravel::config();
    let config = config.section::<HandleConfig>();

    Ok(inertia::render(
        "Settings/ProfileName",
        props! {
            // Not `name`: every page already has one, the name of the application.
            "fullName" => json!({
                "firstName": user.first_name,
                "lastName": user.last_name,
                "latinName": profile.latin_name,
                "pronunciation": profile.pronunciation,
                "order": profile.name_order.unwrap_or(NameOrder::GivenFirst),
            }),
            "latinSuggestion" => names::latin_suggestion(&user.name),
            "handle" => handles::shown(&profile),
            "url" => handles::public_url(&handles::shown(&profile)),
            "addressBase" => handles::public_url(""),
            "qrCode" => qr,
            "nextChangeAt" => handles::next_change_at(user.id).await?.map(|time| time.to_string()),
            "periods" => json!({
                "cooldown": config.cooldown_days,
                "reservation": config.reservation_days,
                "redirect": config.redirect_days.min(config.reservation_days),
            }),
            "suggestions" => handles::suggest(&user.first_name, &user.last_name, user.id).await?,
            "history" => history,
            "disputes" => disputes,
        },
    ))
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateName>,
) -> laravel::Result<Redirect> {
    let name = Name {
        first: form.first_name,
        last: form.last_name.unwrap_or_default(),
        latin: form.latin_name,
        pronunciation: form.pronunciation,
        order: form.name_order,
    };
    if !names::save(&mut user, name).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.name_saved")))
}
