use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::User;

/// `Block` keeps two people apart in both directions; `Quiet` only shows its owner less.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BlockMode {
    Block,
    Quiet,
}

/// What `blocker` set against `blocked`; one row per direction. Lifting keeps the row.
#[model]
pub struct UserBlock {
    pub id: u64,
    pub blocker_id: u64,
    #[belongs_to]
    pub blocker: BelongsTo<User>,
    pub blocked_id: u64,
    #[belongs_to]
    pub blocked: BelongsTo<User>,
    pub mode: BlockMode,
    pub label: String,
    /// For the blocker's eyes only.
    pub reason: Option<String>,
    pub started_at: Timestamp,
    /// `None` lasts until it is lifted.
    pub expires_at: Option<Timestamp>,
    pub lifted_at: Option<Timestamp>,
    /// No new request between the two before this.
    pub request_pause_until: Option<Timestamp>,
    #[default]
    pub version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(UserBlock)]
pub struct UserBlockFactory;

/// A running block without an end between two new accounts, unless a state says otherwise.
impl UserBlockFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<UserBlock> {
        create!(UserBlock {
            blocker: User::factory(),
            blocked: User::factory(),
            mode: BlockMode::Block,
            label: fake.name(),
            reason: Some("Would not take no for an answer.".to_owned()),
            started_at: laravel::now(),
        })
    }

    pub fn quiet(self) -> Self {
        self.state(|block, _| block.mode(BlockMode::Quiet))
    }

    pub fn temporary(self) -> Self {
        self.state(|block, _| block.expires_at(laravel::now() + (7 * 24).hours()))
    }

    pub fn expired(self) -> Self {
        self.state(|block, _| block.expires_at(laravel::now() - 24.hours()))
    }

    pub fn lifted(self) -> Self {
        self.state(|block, _| block.lifted_at(laravel::now()))
    }
}
