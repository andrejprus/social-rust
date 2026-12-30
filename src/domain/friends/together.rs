//! What two friends have in common in posts, and when they were last in touch. Everything here
//! is read as one of the two, through the access rules of posts and replies, so nothing tells
//! that reader of something they may not open. The callers check the friendship first: with it
//! gone there is nothing to show.

use std::collections::HashMap;

use laravel::db::{self, Condition, col};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::posts::{audience, list::excerpt, mentions};
use crate::domain::reactions;
use crate::domain::scroll::Scrolled;
use crate::models::{Comment, CommentAddressee, EVERY_READER, Post, PostAttachment, Reaction, User};

const PER_PAGE: u64 = 10;
const PHOTOS: u64 = 12;
/// The newest of each kind that are looked at; older ones cannot change who was in touch last.
const RECENT: u64 = 2000;

/// Posts that involve `user`: written, signed, or naming them for everybody to see.
fn involving(user: u64) -> Condition {
    col("posts.author_id").eq(user)
        | col("posts.id").is_in(
            db::table("post_coauthors")
                .select(["post_id"])
                .filter(col("post_coauthors.user_id").eq(user) & col("post_coauthors.status").eq("approved")),
        )
        | col("posts.id").is_in(db::table("post_mentions").select(["post_id"]).filter(
            col("post_mentions.user_id").eq(user)
                & col("post_mentions.status").is_in(vec!["linked", "accepted"])
                & col("post_mentions.removed_at").is_null(),
        ))
}

fn published_for(reader: u64) -> Condition {
    col("posts.stage").eq("published") & audience::readable_by(Some(reader))
}

/// The posts `reader` may read that involve both of them.
fn together(reader: u64, friend: u64) -> Condition {
    published_for(reader) & involving(reader) & involving(friend)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    pub id: String,
    pub excerpt: String,
    pub author: String,
    pub published_at: Option<Timestamp>,
}

/// A stretch of the shared chronicle, the newest first.
pub async fn chronicle(reader: u64, friend: u64, cursor: Option<String>) -> laravel::Result<Scrolled<Moment>> {
    let rows = Post::query()
        .filter(together(reader, friend))
        // Named as text: the chronicle holds published posts only, so none lacks the moment.
        .order_by(col("posts.published_at").desc())
        .order_by(Post::id.desc())
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let mut data = Vec::new();
    for post in rows.into_items() {
        let author = User::find(post.author_id).await?.map(|user| user.name);
        data.push(Moment {
            excerpt: excerpt(&mentions::words(&post, reader).await?),
            author: author.unwrap_or_default(),
            published_at: post.published_at,
            id: post.public_id,
        });
    }

    Ok(Scrolled {
        data,
        current: cursor,
        next,
    })
}

#[derive(Debug, Serialize)]
pub struct Photo {
    pub url: String,
    pub alt: String,
    /// The post it was published in.
    pub post: String,
}

/// Pictures of public posts that involve both of them.
pub async fn public_photos(reader: u64, friend: u64) -> laravel::Result<Vec<Photo>> {
    let posts = Post::query()
        .filter(together(reader, friend) & audience::readable_by(None))
        .filter(col("posts.id").is_in(db::table("post_attachments").select(["post_id"])))
        .order_by(Post::published_at.desc())
        .limit(PHOTOS)
        .get()
        .await?;
    let ids: Vec<u64> = posts.iter().map(|post| post.id).collect();
    let attachments = PostAttachment::query()
        .filter(PostAttachment::post_id.is_in(ids))
        .order_by(PostAttachment::position)
        .get()
        .await?;
    let photos = posts
        .iter()
        .flat_map(|post| {
            attachments
                .iter()
                .filter(|attachment| attachment.post_id == post.id)
                .map(|attachment| Photo {
                    url: format!("/posts/{}/media/{}", post.public_id, attachment.id),
                    alt: attachment.alt.clone(),
                    post: post.public_id.clone(),
                })
        })
        .take(PHOTOS as usize)
        .collect();

    Ok(photos)
}

fn latest(found: &mut HashMap<u64, Timestamp>, friend: u64, at: Timestamp) {
    let kept = found.entry(friend).or_insert(at);
    *kept = (*kept).max(at);
}

/// When `reader` was last in touch with each of `friends`, as far as the reader may see it:
/// a post involving both, a reply of one to the other, or a reaction of one to the other's
/// post. Replies without a name never count, nor reactions their author does not put their
/// name to.
pub async fn last_contacts(reader: u64, friends: &[u64]) -> laravel::Result<HashMap<u64, Timestamp>> {
    let mut found = HashMap::new();
    if friends.is_empty() {
        return Ok(found);
    }
    posts_together(reader, friends, &mut found).await?;
    replies(reader, friends, &mut found).await?;
    reacted(reader, friends, &mut found).await?;

    Ok(found)
}

async fn posts_together(reader: u64, friends: &[u64], found: &mut HashMap<u64, Timestamp>) -> laravel::Result<()> {
    let posts = Post::query()
        .filter(published_for(reader) & involving(reader))
        .order_by(Post::published_at.desc())
        .limit(RECENT)
        .get()
        .await?;
    let ids: Vec<u64> = posts.iter().map(|post| post.id).collect();
    let mut involved: HashMap<u64, Vec<u64>> = HashMap::new();
    let signed = db::table("post_coauthors")
        .filter(col("post_coauthors.post_id").is_in(ids.clone()))
        .filter(col("post_coauthors.status").eq("approved"));
    let named = db::table("post_mentions")
        .filter(col("post_mentions.post_id").is_in(ids.clone()))
        .filter(col("post_mentions.status").is_in(vec!["linked", "accepted"]))
        .filter(col("post_mentions.removed_at").is_null());
    for friend in friends {
        for rows in [&signed, &named] {
            let table_ids: Vec<u64> = rows.clone().filter(col("user_id").eq(*friend)).pluck("post_id").await?;
            for post in table_ids {
                involved.entry(post).or_default().push(*friend);
            }
        }
    }
    for post in posts.iter() {
        let Some(at) = post.published_at else {
            continue;
        };
        if friends.contains(&post.author_id) {
            latest(found, post.author_id, at);
        }
        for friend in involved.get(&post.id).into_iter().flatten() {
            latest(found, *friend, at);
        }
    }

    Ok(())
}

/// Replies with a name on them, on posts `reader` may read and in branches they may know of.
async fn replies(reader: u64, friends: &[u64], found: &mut HashMap<u64, Timestamp>) -> laravel::Result<()> {
    let readable = || {
        col("comments.post_id").is_in(db::table("posts").select(["id"]).filter(published_for(reader)))
            & col("comments.deleted_at").is_null()
            & col("comments.anonymous").eq(false)
            & (col("comments.visibility").eq(EVERY_READER)
                | col("comments.private_to_id").eq(reader)
                | col("comments.post_id").is_in(
                    db::table("posts")
                        .select(["id"])
                        .filter(col("posts.author_id").eq(reader)),
                ))
    };
    let posts_of = |authors: Vec<u64>| {
        db::table("posts")
            .select(["id"])
            .filter(col("posts.author_id").is_in(authors))
    };
    let addressed = |to: Vec<u64>| {
        db::table("comment_addressees")
            .select(["comment_id"])
            .filter(col("comment_addressees.user_id").is_in(to))
    };

    // Theirs to the reader: on the reader's post, or answering or naming the reader.
    let theirs = Comment::query()
        .filter(readable() & col("comments.author_id").is_in(friends.to_vec()))
        .filter(
            col("comments.post_id").is_in(posts_of(vec![reader])) | col("comments.id").is_in(addressed(vec![reader])),
        )
        .order_by(Comment::id.desc())
        .limit(RECENT)
        .get()
        .await?;
    for comment in theirs.iter() {
        if let Some(author) = comment.author_id {
            latest(found, author, comment.created_at);
        }
    }

    // The reader's own to them.
    let mine = Comment::query()
        .filter(readable() & col("comments.author_id").eq(reader))
        .filter(
            col("comments.post_id").is_in(posts_of(friends.to_vec()))
                | col("comments.id").is_in(addressed(friends.to_vec())),
        )
        .order_by(Comment::id.desc())
        .limit(RECENT)
        .get()
        .await?;
    let comments: Vec<u64> = mine.iter().map(|comment| comment.id).collect();
    let posts: Vec<u64> = mine.iter().map(|comment| comment.post_id).collect();
    let authors: HashMap<u64, u64> = Post::query()
        .filter(Post::id.is_in(posts))
        .get()
        .await?
        .iter()
        .map(|post| (post.id, post.author_id))
        .collect();
    let named = CommentAddressee::query()
        .filter(CommentAddressee::comment_id.is_in(comments))
        .get()
        .await?;
    for comment in mine.iter() {
        let to = authors.get(&comment.post_id).copied().into_iter().chain(
            named
                .iter()
                .filter(|row| row.comment_id == comment.id)
                .map(|row| row.user_id),
        );
        for friend in to.filter(|id| friends.contains(id)) {
            latest(found, friend, comment.created_at);
        }
    }

    Ok(())
}

async fn reacted(reader: u64, friends: &[u64], found: &mut HashMap<u64, Timestamp>) -> laravel::Result<()> {
    let on_posts_of = |authors: Vec<u64>| {
        col("reactions.target_type").eq(reactions::POST)
            & col("reactions.target_id").is_in(
                db::table("posts")
                    .select(["id"])
                    .filter(published_for(reader) & col("posts.author_id").is_in(authors)),
            )
    };
    let named = reactions::prefs::named_to(reader, friends).await?;
    let theirs: Vec<u64> = friends.iter().copied().filter(|id| named.contains(id)).collect();
    for (by, about) in [(theirs, vec![reader]), (vec![reader], friends.to_vec())] {
        let rows = Reaction::query()
            .filter(Reaction::user_id.is_in(by.clone()) & on_posts_of(about))
            .order_by(Reaction::created_at.desc())
            .limit(RECENT)
            .get()
            .await?;
        if rows.is_empty() {
            continue;
        }
        let targets: Vec<u64> = rows.iter().map(|row| row.target_id).collect();
        let authors: HashMap<u64, u64> = Post::query()
            .filter(Post::id.is_in(targets))
            .get()
            .await?
            .iter()
            .map(|post| (post.id, post.author_id))
            .collect();
        for row in rows.iter() {
            let friend = if row.user_id == reader {
                authors.get(&row.target_id).copied()
            } else {
                Some(row.user_id)
            };
            if let Some(friend) = friend.filter(|id| friends.contains(id)) {
                latest(found, friend, row.created_at);
            }
        }
    }

    Ok(())
}
