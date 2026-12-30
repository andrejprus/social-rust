use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{Post, User};

/// Readable by whoever reads the post.
pub const EVERY_READER: &str = "thread";
/// Readable by the post author and the one who started the private branch.
pub const POST_AUTHOR_ONLY: &str = "post_author";

/// The one the reply answers.
pub const REPLY_TO: &str = "reply_to";
/// Somebody else named by the writer.
pub const MENTION: &str = "mention";

/// A reply under a post. A deleted one keeps its row and loses its words.
#[model]
pub struct Comment {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub parent_id: Option<u64>,
    /// Filled in the same transaction that creates the row.
    pub root_id: Option<u64>,
    #[default]
    pub depth: i64,
    pub author_id: Option<u64>,
    /// Empty once the account is gone.
    #[belongs_to]
    pub author: BelongsTo<Option<User>>,
    pub client_token: String,
    pub body: String,
    #[default]
    pub body_version: i64,
    pub visibility: String,
    pub private_to_id: Option<u64>,
    #[default]
    pub anonymous: bool,
    /// The first reply of a branch that asks something.
    #[default]
    pub is_question: bool,
    pub resolved_at: Option<Timestamp>,
    pub edited_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,
    pub correction_note: Option<String>,
    pub quote_source_id: Option<i64>,
    pub quote_text: Option<String>,
    pub image_path: Option<String>,
    pub image_width: Option<i64>,
    pub image_height: Option<i64>,
    pub image_alt: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CommentAddressee {
    pub id: u64,
    pub comment_id: u64,
    pub user_id: u64,
    pub kind: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct CommentRead {
    pub id: u64,
    pub user_id: u64,
    pub comment_id: u64,
    pub seen_version: i64,
    pub seen_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ThreadState {
    pub id: u64,
    pub user_id: u64,
    pub root_id: u64,
    pub view: String,
    pub position_comment_id: i64,
    /// Replies whose own replies are folded away, as a JSON list.
    pub folded: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A reply its reader put out of their own sight.
#[model]
pub struct CommentHide {
    pub id: u64,
    pub user_id: u64,
    pub comment_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One writer's consent to their branch becoming a post.
#[model]
pub struct PromotionRequest {
    pub id: u64,
    pub root_id: u64,
    pub participant_id: u64,
    pub requested_by: Option<u64>,
    pub status: String,
    /// The replies and their versions the answer is about.
    pub words: String,
    pub new_post_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A discussion or a branch an account follows or keeps quiet.
#[model]
pub struct ThreadFollow {
    pub id: u64,
    pub user_id: u64,
    pub post_id: u64,
    /// The first reply of the branch; nought for the whole discussion.
    pub root_id: i64,
    pub mode: String,
    pub until_solved: bool,
    pub notify_outcome: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What a mark says about a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    Pinned,
    Solution,
    Editorial,
    Clarification,
    Justification,
}

/// A mark on a reply. One that was replaced is kept and says when.
#[model]
pub struct CommentMark {
    pub id: u64,
    pub post_id: u64,
    pub comment_id: u64,
    pub kind: MarkKind,
    pub note: Option<String>,
    pub created_by: Option<u64>,
    pub replaced_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Two branches that speak of the same thing.
#[model]
pub struct CommentLink {
    pub id: u64,
    pub from_id: u64,
    pub to_id: u64,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What a post author decided about the replies under a post.
#[model]
pub struct CommentSetting {
    pub id: u64,
    pub post_id: u64,
    pub replies_open_at: Option<Timestamp>,
    pub replies_close_at: Option<Timestamp>,
    pub closing_note: Option<String>,
    pub reply_policy: String,
    pub open_root_id: Option<i64>,
    pub multiple_reactions: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(CommentSetting)]
pub struct CommentSettingFactory;

/// Replies from whoever may comment, at any time. The other states narrow that.
impl CommentSettingFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<CommentSetting> {
        create!(CommentSetting {
            post_id: 1_u64,
            reply_policy: "everyone".to_owned(),
            multiple_reactions: false,
        })
    }

    /// The time for replies is over.
    pub fn closed(self) -> Self {
        self.state(|settings, _| {
            settings
                .replies_close_at(Some(laravel::now().timestamp() - 1.hours()))
                .closing_note(Some("Thanks, this one is settled.".to_owned()))
        })
    }

    /// Replies open later.
    pub fn scheduled(self) -> Self {
        self.state(|settings, _| settings.replies_open_at(Some(laravel::now().timestamp() + 24.hours())))
    }
}

#[factory(Comment)]
pub struct CommentFactory;

/// A first reply to a public post, read by everyone who reads the post. It has no `root_id`
/// until it is set; `at_root` does that.
impl CommentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Comment> {
        create!(Comment {
            post: Post::factory().public(),
            author: User::factory(),
            client_token: laravel::str::random(24),
            body: fake.sentence(),
            depth: 0,
            anonymous: false,
            visibility: EVERY_READER.to_owned(),
        })
    }

    pub fn deleted(self) -> Self {
        self.state(|comment, _| comment.body(String::new()).deleted_at(Some(laravel::now().timestamp())))
    }

    pub fn edited(self) -> Self {
        self.state(|comment, _| {
            comment
                .body_version(2)
                .edited_at(Some(laravel::now().timestamp() - 1.hours()))
                .correction_note(Some("Fixed the date.".to_owned()))
        })
    }

    pub fn anonymous(self) -> Self {
        self.state(|comment, _| comment.anonymous(true))
    }

    pub fn question(self) -> Self {
        self.state(|comment, _| comment.is_question(true))
    }
}
