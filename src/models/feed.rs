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
    /// Nothing is noted of what the reader sees.
    #[default]
    pub history_private: bool,
    #[default]
    pub history_days: i64,
    pub read_before: Option<Timestamp>,
    #[default]
    pub session_limit: i64,
    /// J and K move from post to post.
    #[default]
    pub keys: bool,
    /// The time zone the reader's days are cut in.
    #[default]
    pub zone: String,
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
    /// The first time.
    pub seen_at: Timestamp,
    /// The latest time, which orders the history.
    pub shown_at: Option<Timestamp>,
    pub read_at: Option<Timestamp>,
    /// Put back among the unread by the reader, whatever else says it was read.
    #[default]
    pub forced_unread: bool,
    #[default]
    pub in_history: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A stretch of one feed that was read through, by when its posts came out.
#[model]
pub struct FeedReadRange {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub tab: String,
    pub from_at: Timestamp,
    pub to_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One change of one post, numbered in the order it happened.
#[model]
pub struct FeedChange {
    pub id: u64,
    pub post_id: u64,
    /// `published`, `revised`, `counters`, `audience` or `withdrawn`.
    pub kind: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(FeedChange)]
pub struct FeedChangeFactory;

impl FeedChangeFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeedChange> {
        create!(FeedChange {
            post_id: 1_u64,
            kind: "revised".to_owned(),
        })
    }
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
