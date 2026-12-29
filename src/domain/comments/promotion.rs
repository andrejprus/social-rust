//! A branch made into a post of its own, once everybody whose words go into it agreed. The
//! post is a draft of the original author's, read by whom the original is; private replies
//! never go into it and anonymous ones stay unsigned.

use std::collections::HashMap;

use laravel::model::{create, update};

use super::{Access, EVERY_READER, access_to};
use crate::config::posts::PostsConfig;
use crate::domain::posts::audience;
use crate::domain::posts::content::Block;
use crate::domain::posts::write::{self, Saved, Submission, Target};
use crate::models::{Audience, Comment, Post, PromotionRequest, User};

pub const PENDING: &str = "pending";
pub const ACCEPTED: &str = "accepted";
pub const DECLINED: &str = "declined";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Forbidden,
    /// Not a branch that others are shown.
    Gone,
    /// Its words are more than one post holds.
    TooLong,
    /// The replies changed since the question was put; it is put again.
    Changed,
}

pub type Outcome = laravel::Result<Result<(), Refused>>;

/// The replies of one branch that may leave it, with what says they are the same as before.
struct Words {
    replies: Vec<Comment>,
    mark: String,
}

impl Words {
    fn writers(&self) -> Vec<u64> {
        let mut writers: Vec<u64> = self.replies.iter().filter_map(|row| row.author_id).collect();
        writers.sort_unstable();
        writers.dedup();

        writers
    }
}

/// Nothing unless the first reply of the branch is one of them.
async fn words(manager: &Access, root: u64) -> laravel::Result<Option<Words>> {
    let rows: Vec<Comment> = Comment::query()
        .filter(Comment::post_id.eq(manager.post.id))
        .filter(Comment::root_id.eq(root))
        .filter(Comment::visibility.eq(EVERY_READER))
        .order_by(Comment::id)
        .get()
        .await?
        .into_iter()
        .collect();
    let shown: Vec<u64> = manager
        .tree_rows(&rows)
        .await?
        .into_iter()
        .filter(|row| row.shown)
        .map(|row| row.id)
        .collect();
    let replies: Vec<Comment> = rows.into_iter().filter(|row| shown.contains(&row.id)).collect();
    if !replies.iter().any(|row| row.id == root && row.parent_id.is_none()) {
        return Ok(None);
    }
    let mark = replies
        .iter()
        .map(|row| format!("{}:{}", row.id, row.body_version))
        .collect::<Vec<_>>()
        .join(",");

    Ok(Some(Words { replies, mark }))
}

async fn requests(root: u64) -> laravel::Result<Vec<PromotionRequest>> {
    Ok(PromotionRequest::query()
        .filter(PromotionRequest::root_id.eq(root))
        .order_by(PromotionRequest::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// One paragraph per reply, signed unless it was written without a name.
async fn blocks(words: &Words) -> laravel::Result<Vec<Block>> {
    let names: HashMap<u64, String> = User::query()
        .filter(User::id.is_in(words.writers()))
        .get()
        .await?
        .iter()
        .map(|user| (user.id, user.name.clone()))
        .collect();
    let anonymous = laravel::lang::get!("comments.anonymous_name");

    Ok(words
        .replies
        .iter()
        .map(|row| {
            let name = row
                .author_id
                .filter(|_| !row.anonymous)
                .and_then(|author| names.get(&author))
                .unwrap_or(&anonymous);

            Block::Paragraph {
                key: format!("r{}", row.id),
                text: format!("{name}: {}", row.body),
                marks: Vec::new(),
                align: None,
            }
        })
        .collect())
}

fn length(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph { text, .. } => text.chars().count(),
            _ => 0,
        })
        .sum()
}

/// Asks everybody who wrote in the branch. Asking again renews the question for those who
/// declined or whose answer is about older words.
pub async fn ask(access: &Access, root: u64) -> Outcome {
    if access.viewer != access.post.author_id {
        return Ok(Err(Refused::Forbidden));
    }
    let Some(found) = words(access, root).await? else {
        return Ok(Err(Refused::Gone));
    };
    let limit = laravel::config().section::<PostsConfig>().max_chars;
    if length(&blocks(&found).await?) > limit {
        return Ok(Err(Refused::TooLong));
    }
    let held = requests(root).await?;
    if held.iter().any(|row| row.new_post_id.is_some()) {
        return Ok(Ok(()));
    }
    let writers = found.writers();
    for writer in writers.iter().copied() {
        let status = if writer == access.viewer { ACCEPTED } else { PENDING };
        match held.iter().find(|row| row.participant_id == writer) {
            Some(row) if row.status == ACCEPTED && row.words == found.mark => {}
            Some(row) => {
                let mut row = row.clone();
                update!(row {
                    status: status.to_owned(),
                    words: found.mark.clone(),
                    requested_by: Some(access.viewer),
                })
                .await?;
            }
            None => {
                create!(PromotionRequest {
                    root_id: root,
                    participant_id: writer,
                    requested_by: Some(access.viewer),
                    status: status.to_owned(),
                    words: found.mark.clone(),
                })
                .await?;
            }
        }
    }
    for row in held {
        if !writers.contains(&row.participant_id) {
            row.delete().await?;
        }
    }
    finish(access, root).await?;

    Ok(Ok(()))
}

/// A writer's own answer to the question put to them.
pub async fn answer(viewer: u64, request: u64, accept: bool) -> Outcome {
    let found = PromotionRequest::find(request).await?;
    let Some(mut row) = found.filter(|row| row.participant_id == viewer && row.new_post_id.is_none()) else {
        return Ok(Err(Refused::Forbidden));
    };
    let Some((_, root)) = super::find(viewer, row.root_id).await? else {
        return Ok(Err(Refused::Gone));
    };
    let Some(post) = Post::find(root.post_id).await? else {
        return Ok(Err(Refused::Gone));
    };
    let Some(manager) = access_to(post.author_id, post).await? else {
        return Ok(Err(Refused::Gone));
    };
    if !accept {
        update!(row {
            status: DECLINED.to_owned()
        })
        .await?;

        return Ok(Ok(()));
    }
    let Some(current) = words(&manager, row.root_id).await? else {
        return Ok(Err(Refused::Gone));
    };
    if row.words != current.mark {
        update!(row {
            status: PENDING.to_owned(),
            words: current.mark,
        })
        .await?;

        return Ok(Err(Refused::Changed));
    }
    let root = row.root_id;
    update!(row {
        status: ACCEPTED.to_owned()
    })
    .await?;
    finish(&manager, root).await?;

    Ok(Ok(()))
}

/// Makes the draft once every writer of the branch as it now is has agreed to these words.
async fn finish(manager: &Access, root: u64) -> laravel::Result<()> {
    let Some(found) = words(manager, root).await? else {
        return Ok(());
    };
    let mut held = requests(root).await?;
    let agreed = |writer: u64| {
        held.iter()
            .any(|row| row.participant_id == writer && row.status == ACCEPTED && row.words == found.mark)
    };
    if held.iter().any(|row| row.new_post_id.is_some()) || !found.writers().into_iter().all(agreed) {
        return Ok(());
    }
    let mut choice = audience::stored(&manager.post).await?;
    choice.audience = Audience::parse(&manager.post.audience).unwrap_or(Audience::OnlyMe);
    let mut submission = Submission {
        blocks: blocks(&found).await?,
        choice,
        language: manager.post.language.clone(),
        ..Submission::default()
    };
    let target = || Target::New(format!("branch-{root}"));
    let mut saved = write::save(manager.viewer, target(), submission.clone()).await?;
    if matches!(saved, Saved::Audience(_)) {
        // Whom the original names can no longer be named; the draft starts closed instead.
        submission.choice = audience::Choice {
            audience: Audience::OnlyMe,
            comment: Audience::OnlyMe,
            ..audience::Choice::default()
        };
        saved = write::save(manager.viewer, target(), submission).await?;
    }
    let Saved::Done { public_id, .. } = saved else {
        return Ok(());
    };
    let draft = Post::first_where(Post::public_id.eq(public_id)).await?;
    if let Some(draft) = draft {
        for row in &mut held {
            update!(row {
                new_post_id: Some(draft.id)
            })
            .await?;
        }
    }

    Ok(())
}

/// Takes back the questions about a branch that lost a reply, where no post was made yet.
pub async fn cancel(root: u64) -> laravel::Result<()> {
    for row in requests(root).await? {
        if row.new_post_id.is_none() {
            row.delete().await?;
        }
    }

    Ok(())
}

/// What one reader is told about the questions of a branch.
#[derive(Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    /// The question put to the reader and not yet answered.
    pub request: Option<u64>,
    /// The reader has agreed.
    pub agreed: bool,
    /// For the post author: how many have not answered, whether one declined, and the draft.
    pub waiting: u64,
    pub declined: bool,
    pub draft: Option<String>,
}

pub async fn standing(access: &Access, root: u64) -> laravel::Result<Option<Standing>> {
    let held = requests(root).await?;
    if held.is_empty() {
        return Ok(None);
    }
    let mine = held.iter().find(|row| row.participant_id == access.viewer);
    let manages = access.viewer == access.post.author_id;
    if mine.is_none() && !manages {
        return Ok(None);
    }
    let mut standing = Standing {
        request: mine.filter(|row| row.status == PENDING).map(|row| row.id),
        agreed: !manages && mine.is_some_and(|row| row.status == ACCEPTED),
        ..Standing::default()
    };
    if manages {
        standing.waiting = held.iter().filter(|row| row.status == PENDING).count() as u64;
        standing.declined = held.iter().any(|row| row.status == DECLINED);
        if let Some(id) = held.iter().find_map(|row| row.new_post_id) {
            standing.draft = Post::find(id).await?.map(|post| post.public_id);
        }
    }

    Ok(Some(standing))
}

/// The first branch of this post where the reader is still to answer.
pub async fn asked(access: &Access, roots: &[u64]) -> laravel::Result<Option<u64>> {
    Ok(PromotionRequest::query()
        .filter(PromotionRequest::participant_id.eq(access.viewer))
        .filter(PromotionRequest::status.eq(PENDING))
        .filter(PromotionRequest::root_id.is_in(roots.to_vec()))
        .order_by(PromotionRequest::id)
        .first()
        .await?
        .map(|row| row.root_id))
}
