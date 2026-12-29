use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FollowStatus {
    /// Waiting for the author.
    Pending,
    Active,
    /// Refused; kept so that asking again waits. The one who asked is never told.
    Declined,
}

/// Who may follow an account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FollowPolicy {
    /// Every member, at once.
    Open,
    /// Whoever the author approves.
    #[default]
    Approval,
    Nobody,
}

/// `follower` reads what `followed` publishes, as far as it is open to them.
#[model]
pub struct Follow {
    pub id: u64,
    pub follower_id: u64,
    #[belongs_to]
    pub follower: BelongsTo<User>,
    pub followed_id: u64,
    #[belongs_to]
    pub followed: BelongsTo<User>,
    pub status: FollowStatus,
    /// Began without approval only because the two are friends.
    #[default]
    pub by_friendship: bool,
    pub started_at: Option<Timestamp>,
    #[default]
    pub paused: bool,
    /// The pause ends on this day by itself.
    pub paused_until: Option<Date>,
    #[default]
    pub hide_reposts: bool,
    #[default]
    pub originals_only: bool,
    /// The chosen interests of the author, as JSON; empty means everything.
    pub topics: String,
    pub cooldown_until: Option<Timestamp>,
    /// The place among the favourites, 1 the highest; zero for everybody else.
    #[default]
    pub fave_rank: i64,
    /// How the follow came about.
    #[default]
    pub via: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Authors somebody recommends together.
#[model]
pub struct StarterSet {
    pub id: u64,
    pub curator_id: u64,
    #[belongs_to]
    pub curator: BelongsTo<User>,
    pub name: String,
    pub description: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct StarterSetAuthor {
    pub id: u64,
    pub starter_set_id: u64,
    #[belongs_to]
    pub starter_set: BelongsTo<StarterSet>,
    pub author_id: u64,
    #[belongs_to]
    pub author: BelongsTo<User>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Follow)]
pub struct FollowFactory;

/// An active follow between two new accounts, unless a state says otherwise.
impl FollowFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Follow> {
        create!(Follow {
            follower: User::factory(),
            followed: User::factory(),
            status: FollowStatus::Active,
            started_at: Some(laravel::now().timestamp()),
            topics: "[]".to_owned(),
        })
    }

    pub fn pending(self) -> Self {
        self.state(|follow, _| follow.status(FollowStatus::Pending).started_at(None::<Timestamp>))
    }

    pub fn declined(self) -> Self {
        self.state(|follow, _| {
            follow
                .status(FollowStatus::Declined)
                .started_at(None::<Timestamp>)
                .cooldown_until(Some(laravel::now().timestamp() + (30 * 24).hours()))
        })
    }

    pub fn paused(self) -> Self {
        self.state(|follow, _| follow.paused(true))
    }
}

#[factory(StarterSet)]
pub struct StarterSetFactory;

impl StarterSetFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<StarterSet> {
        create!(StarterSet {
            curator: User::factory(),
            name: format!("Set {}", laravel::str::random(8)),
            description: "Writers worth a look.".to_owned(),
        })
    }
}
