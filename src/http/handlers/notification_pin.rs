//! Keeping an important event above the history.

use laravel::prelude::*;

use crate::domain::notifications::inbox;
use crate::models::User;

async fn pin(user: u64, id: u64, pinned: bool) -> laravel::Result<Redirect> {
    if !inbox::pin(user, id, pinned).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back())
}

pub async fn store(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    pin(user.id, id, true).await
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    pin(user.id, id, false).await
}
