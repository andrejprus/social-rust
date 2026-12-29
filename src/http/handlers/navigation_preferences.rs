//! The owner's own arrangement of the navigation: pinned sections and the sidebar.

use laravel::http::Redirect;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::navigation;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Arrangement {
    #[serde(default)]
    pinned: Vec<String>,
    #[serde(default)]
    collapsed: bool,
    width: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Arrangement>,
) -> laravel::Result<Redirect> {
    if !navigation::arrange(user.id, &form.pinned, form.collapsed, &form.width).await? {
        let mut errors = InvalidInput::new();
        errors.add("width", lang::get!("sidebar.unknown_width"));
        return Err(errors.into());
    }

    Ok(Redirect::back())
}
