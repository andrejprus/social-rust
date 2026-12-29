use laravel::db::seeder;
use laravel::model::create;

use crate::domain::blocking::{self, Duration, NewBlock, Target};
use crate::models::{BlockMode, User, UserBlock};

use super::{Demo, ensure_not_production};

/// Who restricts whom among the demo accounts: by number, for how long and why.
const PAIRS: [(usize, usize, Duration, &str); 2] = [
    (
        9,
        10,
        Duration::Permanent,
        "Argued with me on the last photo walk and would not let it go.",
    ),
    (7, 8, Duration::Week, "Drum practice videos all night; a week of quiet."),
];

/// One block without an end and one for a week. Running it again keeps the same two rows.
pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    for (number, other, duration, reason) in PAIRS {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            continue;
        };
        blocking::block(
            user.id,
            Target::Handle(demos[other - 1].handle),
            NewBlock {
                mode: BlockMode::Block,
                duration,
                reason: Some(reason.to_owned()),
            },
        )
        .await?;
    }

    Ok(())
}

/// States the list does not show or rarely holds: run out, lifted, and two who block each
/// other.
#[seeder]
pub async fn blocking_states() -> laravel::Result<()> {
    ensure_not_production(&laravel::config().app.env)?;

    let account = || create!(User::factory() { password: laravel::str::random(40) });
    let (one, other, third) = (account().await?.id, account().await?.id, account().await?.id);
    create!(UserBlock::factory().expired() { blocker_id: one, blocked_id: other }).await?;
    create!(UserBlock::factory().lifted() { blocker_id: one, blocked_id: third }).await?;
    create!(UserBlock::factory() { blocker_id: other, blocked_id: third }).await?;
    create!(UserBlock::factory().temporary() { blocker_id: third, blocked_id: other }).await?;

    Ok(())
}
