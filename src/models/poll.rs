use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Post;

/// A poll of a published post: what taking votes needs, beside the words kept in its block.
#[model(table = "post_polls")]
pub struct PostPoll {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub block_key: String,
    pub mode: String,
    pub max_choices: Option<i64>,
    pub scale_min: Option<i64>,
    pub scale_max: Option<i64>,
    pub hint: Option<String>,
    pub closes_at: Option<Timestamp>,
    pub allow_additions: bool,
    pub hide_until_closed: bool,
    pub quorum: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "poll_options")]
pub struct PollOption {
    pub id: u64,
    pub poll_id: u64,
    pub option_key: String,
    pub label: String,
    pub normalized_label: String,
    pub position: i64,
    pub media_asset_id: Option<u64>,
    pub image_alt: Option<String>,
    pub voter_added: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// One person's vote, kept without their name.
#[model(table = "poll_ballots")]
pub struct PollBallot {
    pub id: u64,
    pub poll_id: u64,
    pub ballot_key: String,
    /// Took part without choosing.
    pub abstain: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "poll_answers")]
pub struct PollAnswer {
    pub id: u64,
    pub ballot_id: u64,
    pub option_id: u64,
    pub rank: Option<i64>,
    pub value: Option<i64>,
}
