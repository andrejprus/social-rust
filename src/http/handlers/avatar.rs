//! Profile photos by their direct address, for those who may see the card.

use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};

use crate::domain::privacy::profile::may_see_avatar;
use crate::models::{AVATAR_DISK, User};

/// Anyone else gets the same answer as for a photo that does not exist.
pub async fn show(auth: Auth<User>, Params(file): Params<String>) -> laravel::Result<Response> {
    let path = format!("users/{file}");
    let Some(owner) = User::first_where(User::avatar.eq(path.as_str())).await? else {
        laravel::abort!(404);
    };
    let visitor = auth.user().await?.map(|user| user.id);
    if !may_see_avatar(&owner, visitor).await? {
        laravel::abort!(404);
    }
    let photo: FileResponse = storage::disk(AVATAR_DISK)?.response(&path)?;

    // A narrowed card must not keep showing from a cache.
    Ok(photo.with_header("cache-control", "private, no-cache").into_response())
}
