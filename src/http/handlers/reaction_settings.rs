//! How the owner of the account reacts and what they see of others' reactions.

use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;

use super::posts::invalid;
use crate::domain::reactions::{self, Prefs, builtin, prefs, sets};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Settings {
    #[validate(required, max_length(40))]
    preferred: String,
    #[validate(required, max_length(20))]
    visible_to: String,
    #[serde(default)]
    show_counts: bool,
    #[serde(default)]
    hide_until_voted: bool,
    #[serde(default)]
    animate: bool,
    #[serde(default)]
    vibrate: bool,
    #[serde(default)]
    in_activity: bool,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let chosen = reactions::prefs::of(user.id).await?;

    Ok(inertia::render(
        "Settings/Reactions",
        props! {
            "settings" => serde_json::json!({
                "preferred": chosen.preferred,
                "visibleTo": chosen.visible_to,
                "showCounts": chosen.show_counts,
                "hideUntilVoted": chosen.hide_until_voted,
                "animate": chosen.animate,
                "vibrate": chosen.vibrate,
                "inActivity": chosen.in_activity,
            }),
            "keys" => builtin::KEYS,
            "audiences" => prefs::AUDIENCES,
            "canDesign" => sets::is_editor(&user),
        },
    )
    .into_response())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Settings>,
) -> laravel::Result<Redirect> {
    let chosen = Prefs {
        preferred: form.preferred.clone(),
        visible_to: form.visible_to.clone(),
        show_counts: form.show_counts,
        hide_until_voted: form.hide_until_voted,
        animate: form.animate,
        vibrate: form.vibrate,
        in_activity: form.in_activity,
    };
    if !prefs::save(user.id, &chosen).await? {
        return Err(invalid("preferred", lang::get!("reactions.unknown")));
    }

    Ok(Redirect::back().with("status", lang::get!("reactions.saved")))
}
