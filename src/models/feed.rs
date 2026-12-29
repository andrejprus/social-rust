use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Post, User};

/// A source of a reader's feed that is no account.
#[model]
pub struct FeedSubscription {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// `topic` for now: rubrics and pages are not built.
    pub kind: String,
    pub key: String,
    /// `manual`, `address` or `suggestion`.
    pub via: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Something a reader keeps out of their feeds, for a while or for good.
#[model]
pub struct Mute {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// `author` or `topic`.
    pub kind: String,
    /// The account's id or the topic's key.
    pub key: String,
    /// The one feed it is left out of, or `every`.
    pub tab: String,
    pub until_at: Option<Timestamp>,
    /// The reader's own note; nobody else ever reads it.
    pub reason: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// How one reader's feed opens and what was last seen of it.
#[model]
pub struct FeedPreference {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub tab: String,
    /// `top` or `resume`.
    pub open_at: String,
    pub remember_tab: bool,
    pub auto_refresh: bool,
    /// `newest` or `faves`.
    pub order_by: String,
    pub fave_share: i64,
    pub welcome_seen: bool,
    pub slice_at: Option<Timestamp>,
    pub last_visit_at: Option<Timestamp>,
    pub previous_visit_at: Option<Timestamp>,
    pub last_post_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A post that was on the reader's screen.
#[model]
pub struct FeedRead {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub seen_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Mute)]
pub struct MuteFactory;

/// A topic kept out for good, unless a state says otherwise.
impl MuteFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Mute> {
        create!(Mute {
            user: User::factory(),
            kind: "topic".to_owned(),
            key: "music".to_owned(),
            tab: "every".to_owned(),
            reason: String::new(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|mute, _| mute.until_at(Some(laravel::now().timestamp() - 1.hours())))
    }
}

#[factory(FeedSubscription)]
pub struct FeedSubscriptionFactory;

impl FeedSubscriptionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeedSubscription> {
        create!(FeedSubscription {
            user: User::factory(),
            kind: "topic".to_owned(),
            key: "music".to_owned(),
            via: "manual".to_owned(),
        })
    }
}
