//! Following and muting: the whole discussion of a post can be followed, one branch followed
//! or muted. A muted branch is folded and left out of what counts as unread.

use std::collections::{HashMap, HashSet};

use laravel::model::{create, update};
use serde::Serialize;

use super::{Access, access_to};
use crate::domain::notifications::{self, About, Event, Kind};
use crate::models::{Comment, ThreadFollow};

pub const FOLLOW: &str = "follow";
pub const MUTE: &str = "mute";
/// The place of the whole discussion among the branches.
pub const WHOLE_POST: u64 = 0;

/// What the reader chose for the discussion or for one branch of it.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub muted: bool,
    pub following: bool,
    /// Following ends when the question of the branch is answered.
    pub until_solved: bool,
    /// The reader asked to hear the outcome.
    pub notify_outcome: bool,
}

impl From<&ThreadFollow> for Choice {
    fn from(row: &ThreadFollow) -> Self {
        Self {
            muted: row.mode == MUTE,
            following: row.mode == FOLLOW,
            until_solved: row.until_solved,
            notify_outcome: row.notify_outcome,
        }
    }
}

pub(super) fn place(root: u64) -> i64 {
    i64::try_from(root).unwrap_or(i64::MAX)
}

/// The reader's choices under one post, by branch.
pub async fn of(viewer: u64, post: u64) -> laravel::Result<HashMap<u64, Choice>> {
    Ok(ThreadFollow::query()
        .filter(ThreadFollow::user_id.eq(viewer))
        .filter(ThreadFollow::post_id.eq(post))
        .get()
        .await?
        .iter()
        .filter_map(|row| Some((u64::try_from(row.root_id).ok()?, Choice::from(row))))
        .collect())
}

pub async fn muted(viewer: u64, post: u64) -> laravel::Result<HashSet<u64>> {
    Ok(of(viewer, post)
        .await?
        .into_iter()
        .filter(|(_, choice)| choice.muted)
        .map(|(root, _)| root)
        .collect())
}

/// What is asked for one place; `mode` of nothing takes the choice away.
#[derive(Debug)]
pub struct Wanted {
    pub root: u64,
    pub mode: Option<&'static str>,
    pub until_solved: bool,
    pub notify_outcome: bool,
}

/// Keeps the choice. `false` for a branch the reader is not shown, or muting a whole
/// discussion.
pub async fn set(access: &Access, wanted: Wanted) -> laravel::Result<bool> {
    if wanted.root == WHOLE_POST {
        if wanted.mode == Some(MUTE) {
            return Ok(false);
        }
    } else {
        let branch = Comment::query()
            .filter(Comment::id.eq(wanted.root) & Comment::post_id.eq(access.post.id))
            .filter(access.private_rule())
            .first()
            .await?;
        if branch.is_none_or(|row| row.parent_id.is_some()) {
            return Ok(false);
        }
    }
    let held = ThreadFollow::query()
        .filter(ThreadFollow::user_id.eq(access.viewer))
        .filter(ThreadFollow::post_id.eq(access.post.id))
        .filter(ThreadFollow::root_id.eq(place(wanted.root)))
        .first()
        .await?;
    let Some(mode) = wanted.mode else {
        if let Some(row) = held {
            row.delete().await?;
        }

        return Ok(true);
    };
    let following = mode == FOLLOW;
    let until_solved = following && wanted.until_solved && wanted.root != WHOLE_POST;
    let notify_outcome = following && wanted.notify_outcome;
    match held {
        Some(mut row) => {
            update!(row {
                mode: mode.to_owned(),
                until_solved: until_solved,
                notify_outcome: notify_outcome,
            })
            .await?;
        }
        None => {
            create!(ThreadFollow {
                user_id: access.viewer,
                post_id: access.post.id,
                root_id: place(wanted.root),
                mode: mode.to_owned(),
                until_solved: until_solved,
                notify_outcome: notify_outcome,
            })
            .await?;
        }
    }

    Ok(true)
}

/// The notices of an outcome, one per person: the key is the same however often the branch is
/// answered by the same reply.
async fn announce(access: &Access, recipients: Vec<u64>, root: u64, comment: u64) -> laravel::Result<()> {
    for user in recipients {
        let Some(theirs) = access_to(user, access.post.clone()).await? else {
            continue;
        };
        if theirs.shown(comment).await?.is_none() {
            continue;
        }
        let key = format!("outcome:{root}:{comment}");
        let event = Event::new(user, Kind::OutcomeReached, key, About::Comment(comment))
            .by(access.viewer)
            .on_post(access.post.id);
        notifications::record(event).await?;
    }

    Ok(())
}

/// A question of this branch was answered: who asked to hear of it is told, and who followed
/// only until then stops following.
pub async fn solved(access: &Access, root: u64, comment: u64) -> laravel::Result<()> {
    let held: Vec<ThreadFollow> = ThreadFollow::query()
        .filter(ThreadFollow::post_id.eq(access.post.id))
        .filter(ThreadFollow::root_id.is_in(vec![place(WHOLE_POST), place(root)]))
        .filter(ThreadFollow::mode.eq(FOLLOW))
        .get()
        .await?
        .into_iter()
        .collect();
    let mut recipients: Vec<u64> = held
        .iter()
        .filter(|row| row.notify_outcome && row.user_id != access.viewer)
        .map(|row| row.user_id)
        .collect();
    recipients.sort_unstable();
    recipients.dedup();
    announce(access, recipients, root, comment).await?;
    for row in held.into_iter().filter(|row| row.until_solved) {
        row.delete().await?;
    }

    Ok(())
}
