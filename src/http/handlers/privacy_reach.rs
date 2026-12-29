//! How many people each part of a profile would reach, asked while the owner chooses, on the
//! profile form and already in the questionnaire.

use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::domain::onboarding;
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
    // Before there is a profile, the draft of the questionnaire says what is stored.
    let stored = match profiles::find(user.id).await? {
        Some(profile) => [
            profile.card_audience,
            profile.bio_audience,
            profile.birth_date_audience,
            profile.gender_audience,
        ],
        None => {
            let draft = onboarding::draft(user.id).await?;
            [
                draft.card_audience,
                draft.bio_audience,
                draft.birth_date_audience,
                draft.gender_audience,
            ]
        }
    };
    let audiences = [
        chosen(choices.card, &stored[0]),
        chosen(choices.bio, &stored[1]),
        chosen(choices.birth_date, &stored[2]),
        chosen(choices.gender, &stored[3]),
    ];
    let reach: Map<String, Value> = center::reach_of(user.id, audiences)
        .await?
        .into_iter()
        .map(|(part, reach)| (part.key().to_owned(), json!(reach)))
        .collect();

    Ok(Json(Value::Object(reach)))
}
