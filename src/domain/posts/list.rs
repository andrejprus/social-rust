//! The author's own posts, narrowed by filters before they are counted or paginated.

use laravel::db::{self, Condition, col};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::day_start;
use crate::domain::scroll::Scrolled;
use crate::models::{Audience, Post, PostFormat, PostStage};

const PER_PAGE: u64 = 20;
const EXCERPT: usize = 160;

/// What to show of one's posts. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    pub audience: String,
    pub format: String,
    pub stage: String,
    /// The first and last day of publication.
    pub from: String,
    pub to: String,
    /// The reader's time zone, for the two days.
    pub zone: String,
}

/// Posts with a kept point. A draft whose text was cleared holds nothing else, and has to
/// stay within reach for the text to be had back.
pub(crate) fn pointed() -> Condition {
    col("posts.id").is_in(
        db::table("post_revisions")
            .select(["post_id"])
            .filter(col("post_revisions.kind").eq("checkpoint")),
    )
}

/// The author's posts that are worth a row: a draft that only just came to be and holds
/// nothing is not.
fn holding(author: u64) -> Condition {
    col("posts.author_id").eq(author)
        & (col("posts.stage").ne("draft")
            | col("posts.plain_text").ne("")
            | col("posts.id").is_in(db::table("post_attachments").select(["post_id"]))
            | pointed())
}

/// Every post of the author, wherever it is.
pub async fn total(author: u64) -> laravel::Result<u64> {
    Post::query().filter(holding(author)).count().await
}

/// The day of a post is the day it goes out: the chosen one while it waits for it.
fn dated(within: impl Fn(&'static str) -> Condition) -> Condition {
    let scheduled = col("posts.stage").eq("scheduled") & within("posts.scheduled_at");

    scheduled | (col("posts.stage").ne("scheduled") & within("posts.published_at"))
}

fn matching(author: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let mut wanted = holding(author);
    // The archive and the deleted ones are looked at only when asked for.
    if filters.stage.is_empty() {
        wanted &= col("posts.stage").ne("archived") & col("posts.stage").ne("trashed");
    }
    // A card is not a kind of block: a post of any format can carry one.
    let mut blocks_format = filters.format.clone();
    if filters.format == "link" {
        wanted &= col("posts.canonical_url").is_not_null();
        blocks_format.clear();
    }
    for (column, value, known) in [
        (
            "posts.audience",
            &filters.audience,
            Audience::parse(&filters.audience).is_some(),
        ),
        (
            "posts.format",
            &blocks_format,
            ["text", "image", "mixed", "poll"].contains(&filters.format.as_str()),
        ),
        (
            "posts.stage",
            &filters.stage,
            PostStage::parse(&filters.stage).is_some(),
        ),
    ] {
        if !value.is_empty() {
            wanted &= if known {
                col(column).eq(value.clone())
            } else {
                nothing()
            };
        }
    }
    if !filters.from.is_empty() {
        wanted &=
            day_start(&filters.from, 0, &filters.zone).map_or_else(nothing, |start| dated(|at| col(at).ge(start)));
    }
    if !filters.to.is_empty() {
        wanted &= day_start(&filters.to, 1, &filters.zone).map_or_else(nothing, |end| dated(|at| col(at).lt(end)));
    }

    wanted
}

pub async fn count(author: u64, filters: &Filters) -> laravel::Result<u64> {
    Post::query().filter(matching(author, filters)).count().await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub excerpt: String,
    pub stage: PostStage,
    pub format: PostFormat,
    pub audience: String,
    pub published_at: Option<Timestamp>,
    pub updated_at: Timestamp,
    pub pinned: bool,
    /// When a deleted post is gone for good.
    pub purge_after: Option<Timestamp>,
}

pub fn excerpt(text: &str) -> String {
    use unicode_segmentation::UnicodeSegmentation;

    let mut letters = text.graphemes(true);
    let start: String = letters.by_ref().take(EXCERPT).collect();
    if letters.next().is_some() {
        format!("{start}…")
    } else {
        start
    }
}

pub async fn list(author: u64, filters: &Filters, cursor: Option<String>) -> laravel::Result<Scrolled<Row>> {
    let rows = Post::query()
        .filter(matching(author, filters))
        .order_by(Post::id.desc())
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let items = rows
        .into_items()
        .into_iter()
        .map(|post| Row {
            pinned: super::life::is_pinned(&post),
            purge_after: post.purge_after,
            excerpt: excerpt(&post.plain_text),
            id: post.public_id,
            stage: post.stage,
            format: post.format,
            audience: post.audience,
            published_at: post.published_at,
            updated_at: post.updated_at,
        })
        .collect();

    Ok(Scrolled {
        data: items,
        current: cursor,
        next,
    })
}
