//! The owner's own arrangement of the navigation: pinned sections and the sidebar.

use laravel::http::Redirect;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::navigation::{self, Change, PinAction};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Arrangement {
    /// The module whose pin `action` is about.
    pin: Option<String>,
    action: Option<PinAction>,
    collapsed: Option<bool>,
    width: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Arrangement>,
) -> laravel::Result<Redirect> {
    let change = Change {
        pin: form.pin.zip(form.action),
        collapsed: form.collapsed,
        width: form.width,
    };
    if !navigation::arrange(user.id, &change).await? {
        let mut errors = InvalidInput::new();
        errors.add("width", lang::get!("sidebar.unknown_width"));
        return Err(errors.into());
    }

    Ok(Redirect::back())
}
