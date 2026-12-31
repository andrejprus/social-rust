use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::InvalidInput;

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::handles;
use crate::domain::names::{self, NoControls, OneAlphabet};
use crate::domain::privacy::profile::ProfileRules;
use crate::domain::privacy::{Relation, center};
use crate::domain::profiles::{self, Audiences, Change, Identity};
use crate::domain::registration::{BirthDate, VisibleText};
use crate::models::{OfferedAudience, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfile {
    /// Names and handle are edited on their own screen; absent ones stay as they are.
    #[validate(
        max_length(100),
        VisibleText,
        OneAlphabet,
        NoControls,
        label = "attribute.first_name"
    )]
    first_name: Option<String>,
    #[validate(max_length(100), VisibleText, OneAlphabet, NoControls, label = "attribute.last_name")]
    last_name: Option<String>,
    #[validate(required, before_today, BirthDate, label = "attribute.birth_date")]
    birth_date: Option<Date>,
    #[validate(one_of(["female", "male", "custom"]), label = "attribute.gender")]
    gender: Option<String>,
    #[transform(lowercase)]
    handle: Option<String>,
    #[validate(max_length(500), label = "attribute.bio")]
    bio: Option<String>,
    card_audience: OfferedAudience,
    bio_audience: OfferedAudience,
    birth_date_audience: OfferedAudience,
    gender_audience: OfferedAudience,
    /// The owner has seen who gains access and agrees.
    #[serde(default)]
    confirm_widening: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateAvatar {
    #[validate(
        required,
        image,
        mimes("jpg", "png", "webp"),
        max_kilobytes(2048),
        label = "attribute.avatar"
    )]
    avatar: UploadedFile,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// The owner's form, with what each audience would see.
pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let Some(profile) = profiles::find(user.id).await? else {
        laravel::abort!(404);
    };
    let rules = ProfileRules::of(&profile).await?;
    let preview = async |relation| profiles::full_card(&user, &profile, &rules, &relation).await;

    Ok(inertia::render(
        "Settings/Profile",
        props! {
            "profile" => serde_json::json!({
                "handle": profile.handle,
                "bio": profile.bio,
                "cardAudience": OfferedAudience::shown(&profile.card_audience),
                "bioAudience": OfferedAudience::shown(&profile.bio_audience),
                "birthDateAudience": OfferedAudience::shown(&profile.birth_date_audience),
                "genderAudience": OfferedAudience::shown(&profile.gender_audience),
            }),
            "previews" => serde_json::json!({
                "everyone": preview(Relation::guest()).await?,
                "members": preview(Relation::any_member()).await?,
                "friends": preview(Relation::any_friend()).await?,
                "only_me": preview(Relation::between(user.id, Some(user.id))).await?,
            }),
        },
    ))
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let Some(profile) = profiles::find(user.id).await? else {
        laravel::abort!(404);
    };
    // An unchanged handle is not checked again: it may predate a newer rule.
    let handle = form.handle.clone().unwrap_or_else(|| profile.handle.clone());
    if handle != profile.handle
        && let Err(rejection) = handles::check(&handle, user.id).await?
    {
        return Err(invalid("handle", rejection.message()));
    }
    let (first_name, last_name) = match form.first_name.clone() {
        Some(first) => (
            names::clean(&first),
            names::clean(&form.last_name.clone().unwrap_or_default()),
        ),
        None => (user.first_name.clone(), user.last_name.clone()),
    };
    let audiences = Audiences {
        card: form.card_audience.into(),
        bio: form.bio_audience.into(),
        birth_date: form.birth_date_audience.into(),
        gender: form.gender_audience.into(),
    };
    let confirmed = form.confirm_widening;
    let identity = Identity {
        first_name,
        last_name,
        birth_date: form.birth_date,
        gender: form.gender.clone(),
    };
    let changed = profiles::change(&mut user, &handle, form.bio.clone(), audiences, confirmed, identity).await?;

    match changed {
        Change::Done => Ok(Redirect::back().with("status", lang::get!("flash.profile_saved"))),
        Change::HandleTaken => Err(invalid("handle", lang::get!("validation_rule.handle_taken"))),
        Change::Widens(widening) => Err(invalid("confirm_widening", center::describe(&widening))),
    }
}

pub async fn update_avatar(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateAvatar>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !profiles::set_avatar(&mut user, &form.avatar).await? {
        return Err(invalid("avatar", lang::get!("posts.picture_unreadable")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.avatar_saved")))
}

pub async fn destroy_avatar(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    profiles::remove_avatar(&mut user).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.avatar_removed")))
}
