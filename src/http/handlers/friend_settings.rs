//! Who may ask to be friends, who sees the friend list, and whom one refused for good.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::circles;
use crate::domain::friends::settings::{self, Switches};
use crate::domain::privacy::center::{self, ListAudience, ListRule, Outcome};
use crate::models::{FollowPolicy, User, WhoCanRequest};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFriendSettings {
    who_can_request: WhoCanRequest,
    #[serde(default)]
    requests_paused: bool,
    #[serde(default)]
    contact_sharing: bool,
    friend_list_audience: ListAudience,
    #[serde(default)]
    friend_list_circles: Vec<u64>,
    #[serde(default)]
    friend_list_mutual_only: bool,
    follow_policy: Option<FollowPolicy>,
    #[serde(default)]
    friends_may_follow: bool,
    #[serde(default)]
    follow_invites: bool,
    follow_list_audience: Option<ListAudience>,
    #[serde(default)]
    follow_list_circles: Vec<u64>,
    /// The owner has seen who gains access and agrees.
    #[serde(default)]
    confirm_widening: bool,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let (friend_list, mutual_only) = center::friend_list(user.id).await?;

    Ok(inertia::render(
        "Settings/Friends",
        props! {
            "settings" => settings::of(user.id).await?,
            "friendList" => friend_list,
            "mutualOnly" => mutual_only,
            "followList" => center::follow_list(user.id).await?,
            "circles" => circles::summaries(user.id).await?,
            "refused" => settings::refused(user.id).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdateFriendSettings>,
) -> laravel::Result<Redirect> {
    let friend_list = ListRule {
        audience: form.friend_list_audience,
        circles: form.friend_list_circles,
    };
    let follow_list = form.follow_list_audience.map(|audience| ListRule {
        audience,
        circles: form.follow_list_circles,
    });
    let outcome = center::set_lists(
        user.id,
        friend_list,
        form.friend_list_mutual_only,
        follow_list,
        form.confirm_widening,
    )
    .await?;
    if !matches!(outcome, Outcome::Done) {
        let mut errors = InvalidInput::new();
        errors.add("confirm_widening", lang::get!("privacy.widening_lists"));
        return Err(errors.into());
    }
    let now = settings::of(user.id).await?;
    settings::save(
        user.id,
        Switches {
            who_can_request: form.who_can_request,
            requests_paused: form.requests_paused,
            contact_sharing: form.contact_sharing,
            follow_policy: form.follow_policy.unwrap_or(now.follow_policy),
            friends_may_follow: form.friends_may_follow,
            follow_invites: form.follow_invites,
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
