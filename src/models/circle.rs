use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// The colors a circle can have; the styles hold what each looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CircleColor {
    #[default]
    Blue,
    Green,
    Teal,
    Violet,
    Red,
    Amber,
}

/// The signs a circle can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CircleSymbol {
    #[default]
    Friends,
    Star,
    Heart,
    Home,
    Briefcase,
    School,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CircleAction {
    Added,
    Removed,
}

/// A private list of one's friends.
#[model]
pub struct Circle {
    pub id: u64,
    pub owner_id: u64,
    #[belongs_to]
    pub owner: BelongsTo<User>,
    pub name: String,
    pub color: CircleColor,
    pub symbol: CircleSymbol,
    /// Its members see only what is open to everybody or to all members.
    #[default]
    pub restricted: bool,
    /// Every new friend joins it.
    #[default]
    pub include_new_friends: bool,
    /// Kept at hand above the friend screens.
    #[default]
    pub pinned: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CircleMember {
    pub id: u64,
    pub circle_id: u64,
    #[belongs_to]
    pub circle: BelongsTo<Circle>,
    pub member_id: u64,
    #[belongs_to]
    pub member: BelongsTo<User>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CircleChange {
    pub id: u64,
    pub circle_id: u64,
    #[belongs_to]
    pub circle: BelongsTo<Circle>,
    pub member_id: u64,
    #[belongs_to]
    pub member: BelongsTo<User>,
    /// What one action changed, across circles.
    pub batch: String,
    pub action: CircleAction,
    /// Done by the site itself, for a new or an ended friendship; never undone by hand.
    #[default]
    pub automatic: bool,
    #[default]
    pub reverted: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Circle)]
pub struct CircleFactory;

impl CircleFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Circle> {
        create!(Circle {
            owner: User::factory(),
            name: format!("Circle {}", laravel::str::random(8)),
            color: CircleColor::Blue,
            symbol: CircleSymbol::Friends,
        })
    }

    pub fn restricted(self) -> Self {
        self.state(|circle, _| circle.restricted(true))
    }

    pub fn dynamic(self) -> Self {
        self.state(|circle, _| circle.include_new_friends(true))
    }
}

#[factory(CircleMember)]
pub struct CircleMemberFactory;

impl CircleMemberFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<CircleMember> {
        create!(CircleMember {
            circle: Circle::factory(),
            member: User::factory(),
        })
    }
}
