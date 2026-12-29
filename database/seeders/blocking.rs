use laravel::db::seeder;
use laravel::model::create;

use crate::domain::blocking::{self, Duration, NewBlock, Target};
use crate::models::{BlockMode, User, UserBlock};

use super::{Demo, ensure_not_production};

/// Who restricts whom among the demo accounts: by number, how, for how long and why.
const PAIRS: [(usize, usize, BlockMode, Duration, &str); 3] = [
    (
        9,
        10,
        BlockMode::Block,
        Duration::Permanent,
        "Argued with me on the last photo walk and would not let it go.",
    ),
    (
        7,
        8,
        BlockMode::Block,
        Duration::Week,
        "Drum practice videos all night; a week of quiet.",
    ),
    (
        6,
        5,
        BlockMode::Quiet,
        Duration::Month,
        "Too many drawings at once for a while.",
    ),
];

/// A block without an end, one for a week and a quiet restriction. Running it again keeps the
/// same rows.
pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    for (number, other, mode, duration, reason) in PAIRS {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            continue;
        };
        blocking::block(
            user.id,
            Target::Handle(demos[other - 1].handle),
            NewBlock {
                mode,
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
