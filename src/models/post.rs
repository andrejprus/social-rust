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
    Published,
}

/// What a post holds, for the list filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostFormat {
    #[default]
    Text,
    Image,
    Mixed,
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
}

/// Whether a person or circle named by a post is let in or kept out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ExceptionRule {
    Include,
    Exclude,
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

    /// Published a moment ago, so it can still be taken back.
    pub fn undoable(self) -> Self {
        self.state(|post, _| post.announce_at(Some(laravel::now().timestamp() + 30.seconds())))
    }

    /// An audience this version does not know.
    pub fn unknown_audience(self) -> Self {
        self.state(|post, _| post.audience("somebody"))
    }
}
