//! Who may ask to be friends, who sees the friend list, and whom one refused for good.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::domain::friends::settings::{self, Switches};
use crate::domain::privacy::center::{self, Outcome};
use crate::models::{OfferedAudience, User, WhoCanRequest};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFriendSettings {
    who_can_request: WhoCanRequest,
    #[serde(default)]
    requests_paused: bool,
    #[serde(default)]
    contact_sharing: bool,
    friend_list_audience: OfferedAudience,
    #[serde(default)]
    friend_list_mutual_only: bool,
    /// The owner has seen who gains access and agrees.
    #[serde(default)]
    confirm_widening: bool,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let (audience, mutual_only) = center::friend_list(user.id).await?;

    Ok(inertia::render(
        "Settings/Friends",
        props! {
            "settings" => settings::of(user.id).await?,
            "friendList" => json!({ "audience": audience, "mutualOnly": mutual_only }),
            "refused" => settings::refused(user.id).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdateFriendSettings>,
) -> laravel::Result<Redirect> {
    // Signed-out visitors never reach the list, so there is nothing "everyone" would mean.
    let audience = match form.friend_list_audience {
        OfferedAudience::Everyone => OfferedAudience::Members,
        other => other,
    };
    let outcome =
        center::set_friend_list(user.id, audience, form.friend_list_mutual_only, form.confirm_widening).await?;
    if !matches!(outcome, Outcome::Done) {
        let mut errors = InvalidInput::new();
        errors.add("confirm_widening", lang::get!("privacy.widening_friend_list"));
        return Err(errors.into());
    }
    settings::save(
        user.id,
        Switches {
            who_can_request: form.who_can_request,
            requests_paused: form.requests_paused,
            contact_sharing: form.contact_sharing,
        },
    )
    .await?;

    Ok(Redirect::back().with("status", lang::get!("flash.friend_settings_saved")))
}

/// Lets a refused person ask again. Somebody the owner never refused is not found.
pub async fn destroy_refusal(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<Redirect> {
    if !settings::allow_again(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.refusal_removed")))
}
