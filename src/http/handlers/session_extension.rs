use laravel::prelude::*;

use crate::domain::sessions;
use crate::models::User;

/// "Stay logged in": the idle deadline starts again. The absolute one never moves.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Json<sessions::Deadlines>> {
    let row = match sessions::current_id(&session) {
        Some(id) => sessions::extend(user.id, &id).await?,
        None => None,
    };
    let Some(row) = row else {
        laravel::abort!(404);
    };

    Ok(Json(sessions::deadlines(&row)))
}
