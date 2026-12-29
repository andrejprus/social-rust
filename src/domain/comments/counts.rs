//! What the feed asks about replies, in one go for many posts. Only replies the reader would
//! be shown count; what a count or a date could give away about who wrote is left out.

use std::collections::HashMap;

use laravel::db::col;
use laravel::time::Timestamp;

use super::{blocked_with, private_rule};
use crate::domain::accounts;
use crate::models::{Comment, EVERY_READER, Post, User};

/// The replies under `posts` whose words the reader would be shown. The posts themselves must
/// already be known to be readable.
async fn readable(viewer: u64, posts: &[Post]) -> laravel::Result<Vec<Comment>> {
    if posts.is_empty() {
        return Ok(Vec::new());
    }
    let authors: HashMap<u64, u64> = posts.iter().map(|post| (post.id, post.author_id)).collect();
    let blocked = blocked_with(viewer).await?;
    let found: Vec<Comment> = Comment::query()
        .filter(Comment::post_id.is_in(authors.keys().copied().collect::<Vec<_>>()))
        .filter(col("comments.deleted_at").is_null())
        .get()
        .await?
        .into_iter()
        .filter(|row| {
            let own = authors.get(&row.post_id) == Some(&viewer);
            own || row.visibility == EVERY_READER || row.private_to_id == Some(viewer)
        })
        // A reply without a name stays through a block, or its going would name its writer.
        .filter(|row| row.anonymous || row.author_id.is_some_and(|author| !blocked.contains(&author)))
        .collect();
    let open: Vec<u64> = User::query()
        .filter(User::id.is_in(found.iter().filter_map(|row| row.author_id).collect::<Vec<_>>()))
        .filter(accounts::visible())
        .get()
        .await?
        .iter()
        .map(|user| user.id)
        .collect();

    Ok(found
        .into_iter()
        .filter(|row| row.author_id.is_some_and(|author| open.contains(&author)))
        .collect())
}

/// How many replies the reader is shown under one post.
pub async fn visible(viewer: u64, post: &Post) -> laravel::Result<u64> {
    let found = Comment::query()
        .filter(Comment::post_id.eq(post.id))
        .filter(private_rule(viewer, post.author_id))
        .filter(col("comments.deleted_at").is_null())
        .count()
        .await?;
    // Nothing to sift in the usual case of a post nobody answered.
    if found == 0 {
        return Ok(0);
    }

    Ok(readable(viewer, std::slice::from_ref(post)).await?.len() as u64)
}

/// What the order of a feed makes of the replies of one post.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    /// The latest reply a friend put their name to.
    pub friend_reply: Option<Timestamp>,
    /// Replies of the day before the list was taken.
    pub recent: u64,
}

/// Signals as of `until`. A private or anonymous reply never counts as a friend's: the feed
/// would say who wrote it.
pub async fn signals(
    viewer: u64,
    posts: &[Post],
    friends: &[u64],
    until: Timestamp,
) -> laravel::Result<HashMap<u64, Signals>> {
    use laravel::time::ToSpan;

    let day = until - 24.hours();
    let mut found: HashMap<u64, Signals> = HashMap::new();
    for row in readable(viewer, posts).await? {
        if row.visibility != EVERY_READER || row.created_at > until {
            continue;
        }
        let held = found.entry(row.post_id).or_default();
        held.recent += u64::from(row.created_at > day);
        let friend = !row.anonymous && row.author_id.is_some_and(|author| friends.contains(&author));
        if friend {
            held.friend_reply = held.friend_reply.max(Some(row.created_at));
        }
    }

    Ok(found)
}
