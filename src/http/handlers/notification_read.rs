//! Read, unread and looked at.

use laravel::lang;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;

use crate::domain::notifications::inbox;
use crate::models::User;

/// The most rows one screen marks as looked at.
const SEEN_MOST: usize = 100;

#[laravel::input]
#[validate(authenticated)]
pub struct UpTo {
    /// The moment the list was read at.
    #[validate(required, label = "attribute.until")]
    until: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Seen {
    #[serde(default)]
    ids: Vec<u64>,
}

async fn mark(user: u64, id: u64, read: bool) -> laravel::Result<Redirect> {
    if !inbox::set_read(user, id, read).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back())
}

pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    mark(user.id, id, true).await
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    mark(user.id, id, false).await
}

pub async fn store_all(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpTo>,
) -> laravel::Result<Redirect> {
    let Some(until) = form.until.and_then(|until| until.parse::<Timestamp>().ok()) else {
        let mut errors = InvalidInput::new();
        errors.add("until", lang::get!("notification.bad_moment"));
        return Err(errors.into());
    };
    inbox::read_all(user.id, until).await?;

    Ok(Redirect::back().with("status", lang::get!("notification.all_read")))
}

pub async fn seen(Authenticated(user): Authenticated<User>, Valid(form): Valid<Seen>) -> laravel::Result<Redirect> {
    inbox::seen(user.id, form.ids.into_iter().take(SEEN_MOST).collect()).await?;

    Ok(Redirect::back())
}
