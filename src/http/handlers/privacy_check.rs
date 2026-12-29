//! "What can this person see?", answered for the owner with the reasons.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::privacy::center;
use crate::models::User;

#[laravel::query]
pub struct Person {
    #[serde(default)]
    handle: String,
}

/// A hidden account is answered like a handle nobody has.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<Person>,
) -> laravel::Result<Json<Value>> {
    let found = center::explain(user.id, &query.handle).await?;

    Ok(Json(json!({ "person": found })))
}
