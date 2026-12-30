//! Who is told of a reply. One person is told once, by the strongest reason: answered, named,
//! the post's author, a writer of the branch, a follower of it. Nobody hears of a reply they are
//! not shown.

use std::collections::HashSet;

use super::access_to;
use super::follows::{self, FOLLOW, WHOLE_POST};
use crate::domain::notifications::{self, About, Event, Kind, settings};
use crate::models::{Comment, Post, ThreadFollow};

/// The most people one reply is told to.
const MOST: usize = 200;

/// `false` when nothing new reached them: not shown the reply, or no wish for this reason.
async fn tell(post: &Post, comment: &Comment, words: &str, author: u64, to: u64, kind: Kind) -> laravel::Result<bool> {
    let Some(theirs) = access_to(to, post.clone()).await? else {
        return Ok(false);
    };
    if theirs.shown(comment.id).await?.is_none() {
        return Ok(false);
    }
    // One key for every reason: the first that the reader wants wins.
    let key = format!("comment:{}", comment.id);
    let mut event = Event::new(to, kind, key, About::Comment(comment.id))
        .by(author)
        .on_post(post.id)
        .reading(words);
    event.named = !comment.anonymous;

    notifications::record(event).await
}

/// Tells of a reply just written. Call inside the transaction that stored it.
pub async fn written(
    post: &Post,
    comment: &Comment,
    author: u64,
    answered: Option<u64>,
    mentioned: &[u64],
) -> laravel::Result<()> {
    let root = comment.root_id.unwrap_or(comment.id);
    let mut told = HashSet::from([author]);
    let mut wanted: Vec<(u64, Kind)> = Vec::new();
    wanted.extend(answered.map(|user| (user, Kind::Reply)));
    wanted.extend(mentioned.iter().map(|user| (*user, Kind::CommentMention)));
    wanted.push((post.author_id, Kind::PostComment));
    let writers = Comment::query()
        .filter(Comment::post_id.eq(post.id) & Comment::root_id.eq(Some(root)))
        .filter(Comment::id.lt(comment.id))
        .limit(MOST as u64)
        .get()
        .await?;
    let writers: HashSet<u64> = writers.iter().filter_map(|row| row.author_id).collect();
    for writer in writers {
        if settings::of(writer).await?.reply_scope == "thread" {
            wanted.push((writer, Kind::ThreadReply));
        }
    }
    let followers = ThreadFollow::query()
        .filter(ThreadFollow::post_id.eq(post.id))
        .filter(ThreadFollow::root_id.is_in(vec![follows::place(WHOLE_POST), follows::place(root)]))
        .filter(ThreadFollow::mode.eq(FOLLOW))
        .limit(MOST as u64)
        .get()
        .await?;
    wanted.extend(followers.iter().map(|row| (row.user_id, Kind::FollowedReply)));

    for (user, kind) in wanted.into_iter().take(MOST) {
        if told.contains(&user) || follows::muted(user, post.id).await?.contains(&root) {
            continue;
        }
        if tell(post, comment, &comment.body, author, user, kind).await? {
            told.insert(user);
        }
    }

    Ok(())
}

/// Tells people a change of a reply newly names.
pub async fn named(post: &Post, comment: &Comment, words: &str, author: u64, added: &[u64]) -> laravel::Result<()> {
    for user in added {
        tell(post, comment, words, author, *user, Kind::CommentMention).await?;
    }

    Ok(())
}
