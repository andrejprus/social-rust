//! The author's own posts, narrowed by filters before they are counted or paginated.

use laravel::db::{self, Condition, col};
use laravel::pagination::Paginator;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::domain::day_start;
use crate::domain::friends::Page;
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

fn matching(author: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let mut wanted = col("posts.author_id").eq(author)
        // A draft that only just came to be and holds nothing is not worth a row.
        & (col("posts.stage").ne("draft")
            | col("posts.plain_text").ne("")
            | col("posts.id").is_in(db::table("post_attachments").select(["post_id"])));
    for (column, value, known) in [
        (
            "posts.audience",
            &filters.audience,
            Audience::parse(&filters.audience).is_some(),
        ),
        (
            "posts.format",
            &filters.format,
            ["text", "image", "mixed"].contains(&filters.format.as_str()),
        ),
        (
            "posts.stage",
            &filters.stage,
            ["draft", "published"].contains(&filters.stage.as_str()),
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
        wanted &= day_start(&filters.from, 0, &filters.zone)
            .map_or_else(nothing, |start| col("posts.published_at").ge(start));
    }
    if !filters.to.is_empty() {
        wanted &=
            day_start(&filters.to, 1, &filters.zone).map_or_else(nothing, |end| col("posts.published_at").lt(end));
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

pub async fn list(author: u64, filters: &Filters) -> laravel::Result<Page<Row>> {
    let rows: Paginator<Post> = Post::query()
        .filter(matching(author, filters))
        .order_by(Post::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let items = rows
        .into_items()
        .into_iter()
        .map(|post| Row {
            excerpt: excerpt(&post.plain_text),
            id: post.public_id,
            stage: post.stage,
            format: post.format,
            audience: post.audience,
            published_at: post.published_at,
            updated_at: post.updated_at,
        })
        .collect();

    Ok(Page {
        items,
        total,
        previous,
        next,
    })
}
