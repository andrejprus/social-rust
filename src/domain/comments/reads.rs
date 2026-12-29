//! What each reader has had in front of them, and how they left each branch.

use std::collections::{HashMap, HashSet};

use laravel::model::{create, row};

use super::follows;
use super::thread::{listing, unread};
use super::{Access, private_rule};
use crate::models::{Comment, CommentHide, CommentRead, ThreadState};

/// The most replies reported read in one request.
pub const MOST_AT_ONCE: usize = 100;
/// How a reader may leave a branch.
pub const VIEWS: [&str; 3] = ["auto", "open", "closed"];
/// The most folded replies remembered for one branch.
pub const MOST_FOLDED: usize = 200;

async fn record(viewer: u64, rows: &[&Comment]) -> laravel::Result<()> {
    if rows.is_empty() {
        return Ok(());
    }
    let at = laravel::now().timestamp();
    let rows: Vec<_> = rows
        .iter()
        .map(|comment| {
            row!(CommentRead {
                user_id: viewer,
                comment_id: comment.id,
                seen_version: comment.body_version,
                seen_at: at,
            })
        })
        .collect();
    CommentRead::upsert(
        rows,
        [CommentRead::user_id, CommentRead::comment_id],
        (CommentRead::seen_version, CommentRead::seen_at),
    )
    .await?;

    Ok(())
}

async fn keep_state(viewer: u64, root: u64, view: Option<&str>, position: Option<u64>) -> laravel::Result<()> {
    let found = ThreadState::query()
        .filter(ThreadState::user_id.eq(viewer))
        .filter(ThreadState::root_id.eq(root))
        .first()
        .await?;
    let view = view
        .map(str::to_owned)
        .or_else(|| found.as_ref().map(|state| state.view.clone()))
        .unwrap_or_else(|| "auto".to_owned());
    let position = position
        .and_then(|id| i64::try_from(id).ok())
        .or_else(|| found.as_ref().map(|state| state.position_comment_id))
        .unwrap_or_else(|| i64::try_from(root).unwrap_or_default());
    ThreadState::upsert(
        vec![row!(ThreadState {
            user_id: viewer,
            root_id: root,
            view: view,
            position_comment_id: position,
        })],
        [ThreadState::user_id, ThreadState::root_id],
        (ThreadState::view, ThreadState::position_comment_id),
    )
    .await?;

    Ok(())
}

/// Notes replies as read, in the order they were looked at. Those the reader is not shown are
/// passed over. The last one of each branch is where they stopped.
pub async fn mark(access: &Access, ids: &[u64]) -> laravel::Result<()> {
    let ids: Vec<u64> = ids.iter().copied().take(MOST_AT_ONCE).collect();
    let (order, rows, _) = listing(access, false).await?;
    let shown: HashSet<u64> = order.into_iter().collect();
    let found: Vec<&Comment> = ids
        .iter()
        .filter(|id| shown.contains(id))
        .filter_map(|id| rows.get(id))
        .collect();
    record(access.viewer, &found).await?;
    let mut places: HashMap<u64, u64> = HashMap::new();
    for comment in &found {
        if let Some(root) = comment.root_id {
            places.insert(root, comment.id);
        }
    }
    for (root, place) in places {
        keep_state(access.viewer, root, None, Some(place)).await?;
    }

    Ok(())
}

/// Every reply of one branch the reader is shown, read at once.
pub async fn mark_branch(access: &Access, root: u64) -> laravel::Result<()> {
    let (order, rows, _) = listing(access, false).await?;
    let found: Vec<&Comment> = order
        .iter()
        .filter_map(|id| rows.get(id))
        .filter(|row| row.root_id == Some(root))
        .collect();

    record(access.viewer, &found).await
}

/// Whether there is a branch starting at `root` for this reader.
async fn branch_known(access: &Access, root: u64) -> laravel::Result<bool> {
    let found = Comment::query()
        .filter(Comment::id.eq(root) & Comment::post_id.eq(access.post.id))
        .filter(private_rule(access.viewer, access.post.author_id))
        .first()
        .await?;

    Ok(found.is_some_and(|comment| comment.parent_id.is_none()))
}

/// Keeps how the reader left a branch. `false` where there is no such branch for them.
pub async fn set_view(access: &Access, root: u64, view: &str) -> laravel::Result<bool> {
    if !branch_known(access, root).await? {
        return Ok(false);
    }
    keep_state(access.viewer, root, Some(view), None).await?;

    Ok(true)
}

/// Keeps which replies inside a branch the reader folded; only replies of that branch count.
pub async fn set_folded(access: &Access, root: u64, ids: &[u64]) -> laravel::Result<bool> {
    if !branch_known(access, root).await? {
        return Ok(false);
    }
    let ids: Vec<u64> = ids.iter().copied().take(MOST_FOLDED).collect();
    let kept: Vec<u64> = Comment::query()
        .filter(Comment::root_id.eq(root))
        .filter(Comment::id.is_in(ids))
        .order_by(Comment::id)
        .get()
        .await?
        .iter()
        .map(|comment| comment.id)
        .filter(|id| *id != root)
        .collect();
    keep_state(access.viewer, root, None, None).await?;
    ThreadState::query()
        .filter(ThreadState::user_id.eq(access.viewer))
        .filter(ThreadState::root_id.eq(root))
        .update()
        .folded(Some(serde_json::to_string(&kept)?))
        .await?;

    Ok(true)
}

/// Puts a reply out of the reader's own sight, or brings it back.
pub async fn hide(viewer: u64, comment: u64, hidden: bool) -> laravel::Result<()> {
    let own = CommentHide::user_id.eq(viewer) & CommentHide::comment_id.eq(comment);
    if hidden {
        CommentHide::first_or_create(
            own,
            create!(CommentHide {
                user_id: viewer,
                comment_id: comment,
            }),
        )
        .await?;
    } else {
        CommentHide::query().filter(own).delete().await?;
    }

    Ok(())
}

/// The next new or edited reply after the one the reader is at, in reading order, starting
/// over from the top at the end.
pub async fn next_unread(access: &Access, after: Option<u64>, newest_first: bool) -> laravel::Result<Option<u64>> {
    let (order, rows, read) = listing(access, newest_first).await?;
    let muted = follows::muted(access.viewer, access.post.id).await?;
    let from = after
        .and_then(|after| order.iter().position(|id| *id == after))
        .map_or(0, |at| at + 1);

    Ok(order
        .iter()
        .skip(from)
        .chain(order.iter().take(from))
        .find(|id| {
            rows.get(*id).is_some_and(|row| {
                !row.root_id.is_some_and(|root| muted.contains(&root))
                    && unread(access.viewer, row, read.get(*id).copied()).is_some()
            })
        })
        .copied())
}
