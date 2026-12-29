//! Following or muting a discussion and its branches, for the reader alone.

use laravel::lang;
use laravel::prelude::*;

use super::posts::invalid;
use crate::domain::comments;
use crate::domain::comments::follows::{self, Wanted};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Choice {
    /// The first reply of a branch; nought, or nothing, for the whole discussion.
    #[serde(default)]
    root: u64,
    /// `follow`, `mute` or `none`.
    #[validate(required, max_length(10))]
    mode: String,
    #[serde(default)]
    until_solved: bool,
    #[serde(default)]
    notify_outcome: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
    Valid(form): Valid<Choice>,
) -> laravel::Result<Redirect> {
    let Some(access) = comments::access(user.id, &post).await? else {
        laravel::abort!(404);
    };
    let mode = match form.mode.as_str() {
        "follow" => Some(follows::FOLLOW),
        "mute" => Some(follows::MUTE),
        "none" => None,
        _ => return Err(invalid("mode", lang::get!("comments.bad_follow"))),
    };
    let wanted = Wanted {
        root: form.root,
        mode,
        until_solved: form.until_solved,
        notify_outcome: form.notify_outcome,
    };
    if !follows::set(&access, wanted).await? {
        return Err(invalid("root", lang::get!("comments.unknown_branch")));
    }

    Ok(Redirect::back())
}
