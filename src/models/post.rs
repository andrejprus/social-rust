use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{Circle, User};

/// Where a post stands. A value this version does not know reads as nothing anybody sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostStage {
    #[default]
    Draft,
    /// A draft put aside.
    Shelved,
    /// Finished and waiting for its time; only its author sees it.
    Scheduled,
    Published,
    /// Taken off view by its author and kept.
    Archived,
    /// Deleted, and still to be had back until it is purged.
    Trashed,
}

impl PostStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Shelved => "shelved",
            Self::Scheduled => "scheduled",
            Self::Published => "published",
            Self::Archived => "archived",
            Self::Trashed => "trashed",
        }
    }

    pub fn parse(stored: &str) -> Option<Self> {
        [
            Self::Draft,
            Self::Shelved,
            Self::Scheduled,
            Self::Published,
            Self::Archived,
            Self::Trashed,
        ]
        .into_iter()
        .find(|stage| stage.as_str() == stored)
    }
}

/// What a post holds, for the list filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostFormat {
    #[default]
    Text,
    Image,
    Mixed,
    Poll,
}

/// Why a revision was stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RevisionKind {
    #[default]
    Draft,
    /// Kept before something was cleared.
    Checkpoint,
    Published,
    /// A correction of a published post.
    Edited,
}

/// How much a correction changed, as its author says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EditKind {
    #[default]
    Minor,
    Major,
}

impl EditKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minor => "minor",
            Self::Major => "major",
        }
    }
}

/// Whether a person or circle named by a post is let in or kept out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ExceptionRule {
    Include,
    Exclude,
}

/// What became of one mention of a person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MentionStatus {
    /// Shown as a link; nobody had to be asked.
    #[default]
    Linked,
    /// A public mention waiting for the person's consent.
    Pending,
    Accepted,
    /// Refused when asked.
    Declined,
    /// Turned back into a plain name by the person meant.
    Plain,
    /// The author withdrew the request.
    Cancelled,
}

#[model]
pub struct Post {
    pub id: u64,
    /// The permanent address, fixed when the post is made.
    pub public_id: String,
    pub author_id: u64,
    #[belongs_to]
    pub author: BelongsTo<User>,
    pub client_id: String,
    pub stage: PostStage,
    #[default]
    pub version: i64,
    pub audience: String,
    pub comment_audience: String,
    #[default]
    pub language: String,
    pub plain_text: String,
    #[default]
    pub format: PostFormat,
    pub current_revision_id: Option<u64>,
    #[default]
    pub allow_embed: bool,
    #[default]
    pub allow_reposts: bool,
    #[default]
    pub indexable: bool,
    #[default]
    pub in_catalog: bool,
    pub published_at: Option<Timestamp>,
    /// Until then the author can still take the publication back.
    pub announce_at: Option<Timestamp>,
    pub forked_from_id: Option<u64>,
    pub branch_purpose: Option<String>,
    /// How far along a draft is, from 0 to 100.
    #[default]
    pub readiness: i64,
    pub edited_at: Option<Timestamp>,
    pub edit_note: Option<String>,
    #[default]
    pub history_public: bool,
    pub pinned_at: Option<Timestamp>,
    pub pinned_until: Option<Timestamp>,
    pub pin_position: Option<i64>,
    pub archived_at: Option<Timestamp>,
    pub trashed_at: Option<Timestamp>,
    pub trashed_from: Option<String>,
    pub purge_after: Option<Timestamp>,
    pub set_aside_audience: Option<String>,
    /// When a scheduled post goes out, and the time zone the author chose it in.
    pub scheduled_at: Option<Timestamp>,
    pub scheduled_zone: Option<String>,
    /// Why a scheduled post did not go out, for its author.
    pub schedule_problem: Option<String>,
    /// From then on only its author reads it.
    pub expires_at: Option<Timestamp>,
    /// An outside thing whose end ends the post, a promotion for instance.
    pub expires_with: Option<String>,
    pub expiry_warned_at: Option<Timestamp>,
    /// When the end was told to whatever keeps the post.
    pub expired_at: Option<Timestamp>,
    pub replacement_post_id: Option<u64>,
    /// The address its link card shows.
    pub canonical_url: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What a person asked to sign a post with its author answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CoauthorStatus {
    #[default]
    Invited,
    Approved,
    Declined,
}

#[model]
pub struct PostCoauthor {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub user_id: u64,
    #[default]
    pub status: CoauthorStatus,
    /// The post as it was approved; an approval of an earlier one no longer counts.
    pub approved_mark: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Where one attempt to publish a scheduled post stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    /// Due, and waiting to be taken up or tried again.
    #[default]
    Waiting,
    /// Handed to the queue; nothing has been tried yet.
    Queued,
    Running,
    Done,
    /// Too late to be worth sending out; the post went back to the drafts.
    Skipped,
    /// Left for the author to settle.
    Stuck,
}

impl RunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Skipped => "skipped",
            Self::Stuck => "stuck",
        }
    }
}

/// One scheduled time of one post: unique, so that it is taken up once.
#[model]
pub struct PostPublishRun {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub scheduled_at: Timestamp,
    #[default]
    pub status: RunStatus,
    #[default]
    pub attempts: i64,
    pub next_try_at: Option<Timestamp>,
    pub last_error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// An author whose scheduled posts wait until the queue is taken up again.
#[model]
pub struct PostQueuePause {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PostRevision {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub number: i64,
    pub editor_id: u64,
    pub kind: RevisionKind,
    /// The typed blocks as JSON.
    pub blocks: String,
    pub plain_text: String,
    #[default]
    pub post_version: i64,
    pub checkpoint_name: Option<String>,
    pub note: Option<String>,
    pub edit_kind: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PostAttachment {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub media_asset_id: u64,
    pub block_key: String,
    #[default]
    pub position: i64,
    pub alt: String,
    pub caption: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// How often an author has put each kind of block into a post.
#[model]
pub struct PostBlockUsage {
    pub id: u64,
    pub user_id: u64,
    pub block_type: String,
    pub uses: i64,
}

/// One person mentioned by one post, however often its text names them.
#[model]
pub struct PostMention {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub mention_key: String,
    /// The name as it was written, apart from the name the person has now.
    pub label: String,
    pub status: MentionStatus,
    pub notified_at: Option<Timestamp>,
    /// Set while the text no longer names the person; the row keeps its history.
    pub removed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PostTopic {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub topic: String,
}

#[model]
pub struct PostAudienceMember {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub rule: ExceptionRule,
}

#[model]
pub struct PostAudienceList {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub circle_id: u64,
    #[belongs_to]
    pub circle: BelongsTo<Circle>,
    pub rule: ExceptionRule,
}

/// One change of who may read, as it was and as it became.
#[model]
pub struct PostAudienceChange {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub actor_id: u64,
    pub previous: String,
    pub current: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PostShareLink {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub token_hash: String,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Post> {
        let text: String = fake.sentence();
        create!(Post {
            public_id: laravel::str::random(16),
            author: User::factory(),
            client_id: laravel::str::random(24),
            stage: PostStage::Published,
            audience: "members",
            comment_audience: "members",
            plain_text: text,
            published_at: Some(laravel::now().timestamp()),
        })
    }

    pub fn draft(self) -> Self {
        self.state(|post, _| post.stage(PostStage::Draft).published_at(None::<Timestamp>))
    }

    pub fn only_me(self) -> Self {
        self.state(|post, _| post.audience("only_me"))
    }

    pub fn public(self) -> Self {
        self.state(|post, _| post.audience("everyone").comment_audience("members"))
    }

    /// Waiting for a time a week from now.
    pub fn scheduled(self) -> Self {
        self.state(|post, _| {
            post.stage(PostStage::Scheduled)
                .published_at(None::<Timestamp>)
                .scheduled_at(Some(laravel::now().timestamp() + (7 * 24).hours()))
                .scheduled_zone(Some("Europe/Vilnius".to_owned()))
        })
    }

    /// Published a moment ago, so it can still be taken back.
    pub fn undoable(self) -> Self {
        self.state(|post, _| post.announce_at(Some(laravel::now().timestamp() + 30.seconds())))
    }

    /// An audience this version does not know.
    pub fn unknown_audience(self) -> Self {
        self.state(|post, _| post.audience("somebody"))
    }
}
