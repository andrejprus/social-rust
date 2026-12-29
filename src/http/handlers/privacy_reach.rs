//! How many people each part of a profile would reach, asked while the owner chooses.

use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::domain::privacy::center::{self, chosen};
use crate::domain::profiles;
use crate::models::{OfferedAudience, User};

/// The choices in the form; an absent one means the stored one.
#[laravel::query]
pub struct Choices {
    card: Option<OfferedAudience>,
    bio: Option<OfferedAudience>,
    birth_date: Option<OfferedAudience>,
    gender: Option<OfferedAudience>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(choices): Query<Choices>,
) -> laravel::Result<Json<Value>> {
    let Some(profile) = profiles::find(user.id).await? else {
        laravel::abort!(404);
    };
    let audiences = [
        chosen(choices.card, &profile.card_audience),
        chosen(choices.bio, &profile.bio_audience),
        chosen(choices.birth_date, &profile.birth_date_audience),
        chosen(choices.gender, &profile.gender_audience),
    ];
    let reach: Map<String, Value> = center::reach_of(user.id, audiences)
        .await?
        .into_iter()
        .map(|(part, reach)| (part.key().to_owned(), json!(reach)))
        .collect();

    Ok(Json(Value::Object(reach)))
}
