//! When and from whom a post takes replies. Times are compared as each request comes, so
//! nothing has to run for a discussion to open or close.

use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde::Serialize;

use super::Access;
use crate::models::{Comment, CommentSetting, MentionStatus, PostMention};

/// Whoever may comment on the post.
pub const EVERYONE: &str = "everyone";
/// Of those, only the people the post names.
pub const MENTIONED: &str = "mentioned";
pub const MAX_CLOSING_NOTE: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub opens_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    pub note: Option<String>,
    pub policy: String,
    pub open_root: Option<u64>,
    pub multiple: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            opens_at: None,
            closes_at: None,
            note: None,
            policy: EVERYONE.to_owned(),
            open_root: None,
            multiple: false,
        }
    }
}

pub async fn settings(post: u64) -> laravel::Result<Settings> {
    Ok(CommentSetting::first_where(CommentSetting::post_id.eq(post))
        .await?
        .map_or_else(Settings::default, |row| Settings {
            opens_at: row.replies_open_at,
            closes_at: row.replies_close_at,
            note: row.closing_note.clone(),
            policy: row.reply_policy.clone(),
            open_root: row.open_root_id.and_then(|id| u64::try_from(id).ok()),
            multiple: row.multiple_reactions,
        }))
}

/// Whether the post names this account, in words that were not taken back.
pub async fn named_in(post: u64, user: u64) -> laravel::Result<bool> {
    PostMention::query()
        .filter(PostMention::post_id.eq(post))
        .filter(PostMention::user_id.eq(user))
        .filter(PostMention::status.is_in(vec![MentionStatus::Linked, MentionStatus::Accepted]))
        .filter(laravel::db::col("post_mentions.removed_at").is_null())
        .exists()
        .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The closing time is not after the opening one.
    Order,
    Note,
    Policy,
    /// Not a branch of this post.
    Branch,
}

/// Keeps what the post author decided. The caller has checked that it is theirs to decide.
pub async fn save(access: &Access, wanted: Settings) -> laravel::Result<Result<(), Refused>> {
    if let (Some(opens), Some(closes)) = (wanted.opens_at, wanted.closes_at)
        && closes <= opens
    {
        return Ok(Err(Refused::Order));
    }
    let note = wanted
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(str::to_owned);
    if note
        .as_ref()
        .is_some_and(|note| note.chars().count() > MAX_CLOSING_NOTE)
    {
        return Ok(Err(Refused::Note));
    }
    if ![EVERYONE, MENTIONED].contains(&wanted.policy.as_str()) {
        return Ok(Err(Refused::Policy));
    }
    if let Some(root) = wanted.open_root {
        let branch = Comment::query()
            .filter(Comment::id.eq(root) & Comment::post_id.eq(access.post.id))
            .filter(access.private_rule())
            .first()
            .await?;
        if branch.is_none_or(|row| row.parent_id.is_some()) {
            return Ok(Err(Refused::Branch));
        }
    }
    let open_root = wanted.open_root.and_then(|id| i64::try_from(id).ok());
    match CommentSetting::first_where(CommentSetting::post_id.eq(access.post.id)).await? {
        Some(mut row) => {
            update!(row {
                replies_open_at: wanted.opens_at,
                replies_close_at: wanted.closes_at,
                closing_note: note,
                reply_policy: wanted.policy,
                open_root_id: open_root,
                multiple_reactions: wanted.multiple,
            })
            .await?;
        }
        None => {
            create!(CommentSetting {
                post_id: access.post.id,
                replies_open_at: wanted.opens_at,
                replies_close_at: wanted.closes_at,
                closing_note: note,
                reply_policy: wanted.policy,
                open_root_id: open_root,
                multiple_reactions: wanted.multiple,
            })
            .await?;
        }
    }

    Ok(Ok(()))
}
