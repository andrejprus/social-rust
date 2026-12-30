//! The demo accounts have been through the introduction, but for one who skipped it and one who
//! is still on the way.

use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use crate::domain::welcome::{DESTINATIONS, STEPS};
use crate::models::{User, WelcomeState};

pub(super) async fn demo() -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    for number in 1..=10_usize {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(&email)).await? else {
            continue;
        };
        let (skipped, on_the_way) = (number == 9, number == 10);
        let step = STEPS[if on_the_way { 3 } else { STEPS.len() - 1 }];
        let done = STEPS[..if on_the_way { 3 } else { STEPS.len() }].join(",");
        let mut row = WelcomeState::first_or_create(
            WelcomeState::user_id.eq(user.id),
            create!(WelcomeState {
                user_id: user.id,
                step: step,
                done: &done,
                return_to: DESTINATIONS[0].0,
            }),
        )
        .await?;
        let closed: Timestamp = now - (24 * number as i64).hours();
        update!(row {
            step: step.to_owned(),
            done: done.clone(),
            return_to: DESTINATIONS[number % DESTINATIONS.len()].0.to_owned(),
            empty_feed: skipped,
            opened_at: Some(closed),
            skipped_at: skipped.then_some(closed),
            completed_at: (!skipped && !on_the_way).then_some(closed),
        })
        .await?;
    }

    Ok(())
}
