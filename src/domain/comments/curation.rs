//! What is made of a reply after it was written: pinned, taken as the solution, noted, linked
//! to another branch. The post author curates the whole discussion, the one who asked a
//! question its answers, and a writer adds reasons to their own.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::Timestamp;

use super::Access;
use crate::config::discussions::DiscussionsConfig;
use crate::models::{Comment, CommentLink, CommentMark, MarkKind, User};

/// The longest note on a reply.
pub const MAX_MARK_NOTE: usize = 500;
/// The most reasons one writer adds to one reply.
pub const MAX_JUSTIFICATIONS: u64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The reader has no say over this reply.
    Forbidden,
    /// Its branch asks nothing.
    NotAQuestion,
    /// A note was asked for, or one too long.
    Note,
    /// The two replies cannot be linked.
    Link,
    /// Read by fewer than the question it would answer.
    Private,
}

pub type Outcome = laravel::Result<Result<(), Refused>>;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// The author of the post looks after its discussion.
pub fn manages(access: &Access) -> bool {
    access.viewer == access.post.author_id
}

pub async fn edits(access: &Access) -> laravel::Result<bool> {
    if manages(access) {
        return Ok(true);
    }
    let editors = laravel::config().section::<DiscussionsConfig>().editors.clone();
    if editors.is_empty() {
        return Ok(false);
    }

    Ok(User::find(access.viewer)
        .await?
        .is_some_and(|user| editors.contains(&user.email.to_lowercase())))
}

/// The first reply of the branch a reply is in.
async fn root_of(comment: &Comment) -> laravel::Result<Comment> {
    match comment.root_id.filter(|root| *root != comment.id) {
        Some(root) => Comment::find_or_fail(root).await,
        None => Ok(comment.clone()),
    }
}

/// Whether the viewer asked the question of this branch, or looks after the discussion.
fn asks(access: &Access, root: &Comment) -> bool {
    manages(access) || root.author_id == Some(access.viewer)
}

async fn active(post: u64, kind: MarkKind) -> laravel::Result<Vec<CommentMark>> {
    Ok(CommentMark::query()
        .filter(CommentMark::post_id.eq(post))
        .filter(CommentMark::kind.eq(kind))
        .filter(col("comment_marks.replaced_at").is_null())
        .get()
        .await?
        .into_iter()
        .collect())
}

async fn replace(mark: &mut CommentMark) -> laravel::Result<()> {
    update!(mark {
        replaced_at: Some(now())
    })
    .await?;

    Ok(())
}

async fn add(access: &Access, comment: u64, kind: MarkKind, note: Option<String>) -> laravel::Result<()> {
    create!(CommentMark {
        post_id: access.post.id,
        comment_id: comment,
        kind: kind,
        note: note,
        created_by: Some(access.viewer),
    })
    .await?;

    Ok(())
}

/// Pins a reply of the post author's own, in place of the one pinned before.
pub async fn pin(access: &Access, comment: &Comment) -> Outcome {
    // Pinning an anonymous reply of one's own would tell who wrote it.
    let own = comment.author_id == Some(access.viewer) && !comment.anonymous;
    if !manages(access) || !own {
        return Ok(Err(Refused::Forbidden));
    }
    db::transaction(async |_| {
        let held = active(access.post.id, MarkKind::Pinned).await?;
        if held.iter().any(|mark| mark.comment_id == comment.id) {
            return Ok(Ok(()));
        }
        for mut mark in held {
            replace(&mut mark).await?;
        }
        add(access, comment.id, MarkKind::Pinned, None).await?;

        Ok(Ok(()))
    })
    .await
}

pub async fn unpin(access: &Access, comment: &Comment) -> Outcome {
    if !manages(access) {
        return Ok(Err(Refused::Forbidden));
    }
    for mut mark in active(access.post.id, MarkKind::Pinned).await? {
        if mark.comment_id == comment.id {
            replace(&mut mark).await?;
        }
    }

    Ok(Ok(()))
}

/// The solutions of one branch that are in force.
async fn solutions(access: &Access, root: u64) -> laravel::Result<Vec<CommentMark>> {
    let mut found = Vec::new();
    for mark in active(access.post.id, MarkKind::Solution).await? {
        let held = Comment::find(mark.comment_id).await?;
        if held.is_some_and(|comment| comment.root_id == Some(root)) {
            found.push(mark);
        }
    }

    Ok(found)
}

/// Takes a reply as the answer to its branch's question. One taken before stays, marked as
/// an earlier solution.
pub async fn solve(access: &Access, comment: &Comment) -> Outcome {
    let mut root = root_of(comment).await?;
    if !root.is_question || comment.id == root.id {
        return Ok(Err(Refused::NotAQuestion));
    }
    if !asks(access, &root) {
        return Ok(Err(Refused::Forbidden));
    }
    // Others would be told the question is answered without being shown the answer.
    if comment.visibility != root.visibility {
        return Ok(Err(Refused::Private));
    }
    let done = db::transaction(async |_| {
        let held = solutions(access, root.id).await?;
        if held.iter().any(|mark| mark.comment_id == comment.id) {
            return Ok(false);
        }
        for mut mark in held {
            replace(&mut mark).await?;
        }
        add(access, comment.id, MarkKind::Solution, None).await?;
        update!(root {
            resolved_at: Some(now())
        })
        .await?;

        Ok(true)
    })
    .await?;
    if done {
        super::follows::solved(access, root.id, comment.id).await?;
    }

    Ok(Ok(()))
}

/// Opens a question again, from the question itself or from the reply taken as its answer.
pub async fn reopen(access: &Access, comment: &Comment) -> Outcome {
    let mut root = root_of(comment).await?;
    if !root.is_question {
        return Ok(Err(Refused::NotAQuestion));
    }
    if !asks(access, &root) {
        return Ok(Err(Refused::Forbidden));
    }
    db::transaction(async |_| {
        for mut mark in solutions(access, root.id).await? {
            replace(&mut mark).await?;
        }
        update!(root {
            resolved_at: None::<Timestamp>
        })
        .await?;

        Ok(Ok(()))
    })
    .await
}

/// Marks a reply as making the question of its branch clearer, or takes the mark off.
pub async fn clarify(access: &Access, comment: &Comment, on: bool) -> Outcome {
    let root = root_of(comment).await?;
    if !root.is_question || comment.id == root.id {
        return Ok(Err(Refused::NotAQuestion));
    }
    if !asks(access, &root) {
        return Ok(Err(Refused::Forbidden));
    }
    let held: Vec<CommentMark> = active(access.post.id, MarkKind::Clarification)
        .await?
        .into_iter()
        .filter(|mark| mark.comment_id == comment.id)
        .collect();
    match (on, held.is_empty()) {
        (true, true) => add(access, comment.id, MarkKind::Clarification, None).await?,
        (false, false) => {
            for mut mark in held {
                replace(&mut mark).await?;
            }
        }
        _ => {}
    }

    Ok(Ok(()))
}

fn noted(note: &str) -> Option<String> {
    let note = note.trim();

    (!note.is_empty() && note.chars().count() <= MAX_MARK_NOTE).then(|| note.to_owned())
}

/// Writes the editorial note of a reply, or takes it off where `note` is empty.
pub async fn annotate(access: &Access, comment: &Comment, note: &str) -> Outcome {
    if !edits(access).await? {
        return Ok(Err(Refused::Forbidden));
    }
    let wanted = noted(note);
    if wanted.is_none() && !note.trim().is_empty() {
        return Ok(Err(Refused::Note));
    }
    db::transaction(async |_| {
        let held: Vec<CommentMark> = active(access.post.id, MarkKind::Editorial)
            .await?
            .into_iter()
            .filter(|mark| mark.comment_id == comment.id)
            .collect();
        if held.iter().any(|mark| mark.note == wanted) {
            return Ok(Ok(()));
        }
        for mut mark in held {
            replace(&mut mark).await?;
        }
        if let Some(note) = wanted {
            add(access, comment.id, MarkKind::Editorial, Some(note)).await?;
        }

        Ok(Ok(()))
    })
    .await
}

/// Adds a reason to one's own answer in a question branch, also once it is solved.
pub async fn justify(access: &Access, comment: &Comment, note: &str) -> Outcome {
    let root = root_of(comment).await?;
    if !root.is_question || comment.id == root.id {
        return Ok(Err(Refused::NotAQuestion));
    }
    if comment.author_id != Some(access.viewer) {
        return Ok(Err(Refused::Forbidden));
    }
    let Some(note) = noted(note) else {
        return Ok(Err(Refused::Note));
    };
    let held = CommentMark::query()
        .filter(CommentMark::comment_id.eq(comment.id))
        .filter(CommentMark::kind.eq(MarkKind::Justification))
        .get()
        .await?;
    // The same reason sent twice is one reason.
    if held.iter().any(|mark| mark.note.as_deref() == Some(note.as_str())) {
        return Ok(Ok(()));
    }
    if held.len() as u64 >= MAX_JUSTIFICATIONS {
        return Ok(Err(Refused::Note));
    }
    add(access, comment.id, MarkKind::Justification, Some(note)).await?;

    Ok(Ok(()))
}

/// Links two branches of one post. Both replies are ones the post author is shown.
pub async fn link(access: &Access, from: &Comment, to: &Comment) -> Outcome {
    if !manages(access) {
        return Ok(Err(Refused::Forbidden));
    }
    if from.post_id != to.post_id || from.root_id == to.root_id {
        return Ok(Err(Refused::Link));
    }
    let held = CommentLink::query()
        .filter(
            (CommentLink::from_id.eq(from.id) & CommentLink::to_id.eq(to.id))
                | (CommentLink::from_id.eq(to.id) & CommentLink::to_id.eq(from.id)),
        )
        .exists()
        .await?;
    if !held {
        create!(CommentLink {
            from_id: from.id,
            to_id: to.id,
            created_by: Some(access.viewer),
        })
        .await?;
    }

    Ok(Ok(()))
}

pub async fn unlink(access: &Access, from: u64, to: u64) -> Outcome {
    if !manages(access) {
        return Ok(Err(Refused::Forbidden));
    }
    CommentLink::query()
        .filter(
            (CommentLink::from_id.eq(from) & CommentLink::to_id.eq(to))
                | (CommentLink::from_id.eq(to) & CommentLink::to_id.eq(from)),
        )
        .delete()
        .await?;

    Ok(Ok(()))
}

/// Takes the marks and links of a reply that loses its words. A question whose solution it
/// was is open again.
pub async fn forget(comment: &Comment) -> laravel::Result<()> {
    if let Some(root) = comment.root_id {
        super::promotion::cancel(root).await?;
    }
    let solved = CommentMark::query()
        .filter(CommentMark::comment_id.eq(comment.id))
        .filter(CommentMark::kind.eq(MarkKind::Solution))
        .filter(col("comment_marks.replaced_at").is_null())
        .exists()
        .await?;
    CommentMark::query()
        .filter(CommentMark::comment_id.eq(comment.id))
        .delete()
        .await?;
    CommentLink::query()
        .filter(CommentLink::from_id.eq(comment.id) | CommentLink::to_id.eq(comment.id))
        .delete()
        .await?;
    if solved
        && let Some(root) = comment.root_id
        && let Some(mut root) = Comment::find(root).await?
    {
        update!(root {
            resolved_at: None::<Timestamp>
        })
        .await?;
    }

    Ok(())
}
