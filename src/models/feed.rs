use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::civil::Date;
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
    /// `newest`, `faves` or `weighted`.
    pub order_by: String,
    pub fave_share: i64,
    /// The priorities of the reader's own order, as JSON.
    #[default]
    pub ranking: String,
    /// The ones before the last change, for taking it back.
    pub ranking_previous: Option<String>,
    /// A second set to compare with.
    pub ranking_alt: Option<String>,
    pub welcome_seen: bool,
    pub slice_at: Option<Timestamp>,
    pub last_visit_at: Option<Timestamp>,
    pub previous_visit_at: Option<Timestamp>,
    pub last_post_id: Option<u64>,
    /// The card the reader was at in each feed, as JSON.
    #[default]
    pub last_posts: String,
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
    /// How the feed is laid out, as JSON.
    #[default]
    pub view: String,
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

/// The order of one reading of a feed, kept so that positions stay.
#[model]
pub struct FeedWindow {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub token: String,
    pub list_key: String,
    /// The posts in order, each with why it stands there, as JSON.
    pub entries: String,
    /// Where the next stretch of older posts starts.
    pub rest_at: Option<Timestamp>,
    pub rest_id: Option<i64>,
    pub slice_at: Timestamp,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One of the reader's own rules for what stays out of their feeds.
#[model]
pub struct FeedRule {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// `word`, `gallery`, `attachments` or `domain`.
    pub kind: String,
    /// The words one per line, the number of pictures or the host.
    pub value: String,
    /// `hide` or `keep`.
    pub action: String,
    /// `body` or `title`.
    pub field: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub include_quotes: bool,
    /// An author the rule leaves alone.
    pub except_author_id: Option<u64>,
    /// The last day it holds.
    pub active_until: Option<Date>,
    /// Rules are tried in this order; the first that fits a post decides.
    pub position: i64,
    /// The feeds it rests in, as a JSON list.
    pub paused_tabs: String,
    pub enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(FeedRule)]
pub struct FeedRuleFactory;

/// A word to hide, unless a state says otherwise.
impl FeedRuleFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeedRule> {
        create!(FeedRule {
            user: User::factory(),
            kind: "word".to_owned(),
            value: "spoiler".to_owned(),
            action: "hide".to_owned(),
            field: "body".to_owned(),
            case_sensitive: false,
            whole_word: true,
            include_quotes: false,
            position: 1_i64,
            paused_tabs: "[]".to_owned(),
            enabled: true,
        })
    }

    pub fn expired(self) -> Self {
        self.state(|rule, _| {
            let yesterday = laravel::now().timestamp() - 48.hours();
            rule.active_until(yesterday.in_tz("UTC").ok().map(|zoned| zoned.date()))
        })
    }
}

/// What a reader decided about a stack of repeats.
#[model]
pub struct FeedChoice {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// `split`, `prefer`, `allow_copies`, `expanded` or `hide_shell`.
    pub kind: String,
    /// What the repeats share, or `author:<id>`.
    pub cluster_key: String,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(FeedChoice)]
pub struct FeedChoiceFactory;

/// A stack left open, unless a state says otherwise.
impl FeedChoiceFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeedChoice> {
        create!(FeedChoice {
            user: User::factory(),
            post: Post::factory(),
            kind: "expanded".to_owned(),
            cluster_key: "en|link:example.com".to_owned(),
        })
    }

    /// A copy kept out of the feed.
    pub fn hidden(self) -> Self {
        self.state(|choice, _| choice.kind("hide_shell".to_owned()))
    }
}

/// A feed the reader puts together.
#[model]
pub struct FeedSet {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub name: String,
    /// How its posts are chosen, in the owner's words.
    pub description: String,
    /// One of the built-in covers.
    pub cover: String,
    /// The owner's own picture, shown in place of the built-in one.
    pub cover_path: Option<String>,
    /// What the picture shows, said with it.
    pub cover_alt: Option<String>,
    pub match_all: bool,
    /// How many days back it reaches from now; nought has no end.
    pub window_days: i64,
    /// Set while its composition can be copied by link.
    pub share_token: Option<String>,
    pub forked_from_id: Option<u64>,
    /// The changes of the set it was copied from are offered.
    pub follow_updates: bool,
    /// Those of its conditions too.
    pub inherit_criteria: bool,
    /// The revision of the origin last taken over.
    pub origin_revision: i64,
    /// Counts the changes of what it is made of.
    #[default]
    pub revision: i64,
    /// The digit that opens it.
    pub hotkey: Option<i64>,
    pub position: i64,
    /// A tab of the home screen.
    #[default]
    pub on_home: bool,
    /// The home screen opens on it.
    #[default]
    pub starts_home: bool,
    /// Not shown before this day.
    pub hidden_until: Option<Date>,
    pub last_opened_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(FeedSet)]
pub struct FeedSetFactory;

/// A set with no source yet, unless a state says otherwise.
impl FeedSetFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeedSet> {
        create!(FeedSet {
            user: User::factory(),
            name: "Reading list".to_owned(),
            description: String::new(),
            cover: "general".to_owned(),
            match_all: false,
            window_days: 0_i64,
            follow_updates: false,
            inherit_criteria: true,
            origin_revision: 0_i64,
            position: 1_i64,
        })
    }

    /// Not shown until next month.
    pub fn out_of_season(self) -> Self {
        self.state(|set, _| {
            let later = laravel::now().timestamp() + (30 * 24).hours();
            set.hidden_until(later.in_tz("UTC").ok().map(|zoned| zoned.date()))
        })
    }

    pub fn shared(self) -> Self {
        self.state(|set, _| set.share_token(Some(laravel::str::random(32))))
    }
}

/// Something a set draws from.
#[model]
pub struct FeedSetSource {
    pub id: u64,
    pub feed_set_id: u64,
    #[belongs_to]
    pub feed_set: BelongsTo<FeedSet>,
    /// `author`, `topic` or `set`.
    pub kind: String,
    /// The account's or the set's id, or the topic's key.
    pub key: String,
    /// Left out when the composition is shared.
    #[default]
    pub private: bool,
    /// Came with a copy.
    #[default]
    pub inherited: bool,
    /// Came with a copy and was taken off.
    #[default]
    pub dropped: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(FeedSetSource)]
pub struct FeedSetSourceFactory;

impl FeedSetSourceFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeedSetSource> {
        create!(FeedSetSource {
            feed_set: FeedSet::factory(),
            kind: "topic".to_owned(),
            key: "music".to_owned(),
        })
    }
}

/// A condition of a set.
#[model]
pub struct FeedSetCriterion {
    pub id: u64,
    pub feed_set_id: u64,
    #[belongs_to]
    pub feed_set: BelongsTo<FeedSet>,
    pub group_no: i64,
    /// `topic`, `author`, `language`, `format` or `link`.
    pub field: String,
    pub value: String,
    #[default]
    pub inherited: bool,
    #[default]
    pub dropped: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(FeedSetCriterion)]
pub struct FeedSetCriterionFactory;

impl FeedSetCriterionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FeedSetCriterion> {
        create!(FeedSetCriterion {
            feed_set: FeedSet::factory(),
            group_no: 1_i64,
            field: "language".to_owned(),
            value: "en".to_owned(),
        })
    }
}

/// What a reader's hiding rules say of one post, kept until the post or the rules change.
#[model]
pub struct FeedVerdict {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    /// The rules and blocks it was worked out under.
    pub digest: String,
    /// The rule that keeps it out of each feed, where one does.
    pub all_rule: Option<i64>,
    pub following_rule: Option<i64>,
    pub close_rule: Option<i64>,
    pub faves_rule: Option<i64>,
    /// The same for a set of one's own, where no rule rests.
    pub set_rule: Option<i64>,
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
