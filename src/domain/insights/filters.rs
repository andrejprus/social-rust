//! What of one's own publications a report covers: the period, the one it is compared with,
//! where posts were met, their form and a single publication.

use laravel::db::col;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use super::{KEEP_DAYS, days_before, today};
use crate::domain::posts::list;
use crate::models::{Post, PostStage};

/// The periods on offer, in days; the middle one is the usual.
pub const PERIODS: [i64; 3] = [7, 28, 90];
const USUAL: i64 = 28;

/// A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Filters {
    pub period: String,
    /// The first and last day of a period of one's own choosing.
    pub from: String,
    pub to: String,
    /// Empty for the period just before, `none` for no comparison.
    pub compare: String,
    pub source: String,
    pub format: String,
    pub post: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub from: Date,
    pub to: Date,
}

impl Range {
    pub fn days(&self) -> i64 {
        i64::from((self.to - self.from).get_days()) + 1
    }

    pub fn holds(&self, day: &str) -> bool {
        day >= self.from.to_string().as_str() && day <= self.to.to_string().as_str()
    }
}

impl Filters {
    /// Days that are still kept, never later than today.
    pub fn range(&self) -> Range {
        let today = today();
        let oldest = days_before(today, KEEP_DAYS - 1);
        let chosen = |text: &str| text.parse::<Date>().ok().map(|date| date.clamp(oldest, today));
        let (from, to) = (chosen(&self.from), chosen(&self.to));
        if from.is_some() || to.is_some() {
            let to = to.unwrap_or(today);
            return Range {
                from: from.unwrap_or_else(|| days_before(to, USUAL - 1).max(oldest)).min(to),
                to,
            };
        }
        let days = self
            .period
            .parse()
            .ok()
            .filter(|days| PERIODS.contains(days))
            .unwrap_or(USUAL);

        Range {
            from: days_before(today, days - 1),
            to: today,
        }
    }

    /// The period of the same length just before, where its views are all still kept.
    pub fn previous(&self) -> Option<Range> {
        if self.compare == "none" {
            return None;
        }
        let range = self.range();
        let to = days_before(range.from, 1);
        let from = days_before(to, range.days() - 1);

        (from > days_before(today(), KEEP_DAYS)).then_some(Range { from, to })
    }

    /// Whether only a part of one's views is counted, so that a total may stand for few.
    pub fn narrowed(&self) -> bool {
        !(self.source.is_empty() && self.post.is_empty() && self.format.is_empty())
    }
}

/// The publications of one author that others can or could meet.
pub async fn publications(author: u64) -> laravel::Result<Vec<Post>> {
    Ok(Post::query()
        .filter(Post::author_id.eq(author))
        .order_by(col("posts.published_at").desc())
        .get()
        .await?
        .into_iter()
        .filter(|post| matches!(post.stage, PostStage::Published | PostStage::Archived))
        .collect())
}

/// Those of them the filters name.
pub async fn scope(author: u64, filters: &Filters) -> laravel::Result<Vec<Post>> {
    Ok(publications(author)
        .await?
        .into_iter()
        .filter(|post| filters.post.is_empty() || post.public_id == filters.post)
        .filter(|post| {
            filters.format.is_empty()
                || serde_json::to_value(post.format).is_ok_and(|format| format == filters.format.as_str())
        })
        .collect())
}

/// One publication as the filter offers it.
#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    pub id: String,
    pub excerpt: String,
    pub format: String,
}

pub async fn choices(author: u64) -> laravel::Result<Vec<Choice>> {
    Ok(publications(author)
        .await?
        .into_iter()
        .take(100)
        .map(|post| Choice {
            excerpt: short(&post.plain_text),
            format: serde_json::to_value(post.format)
                .ok()
                .and_then(|format| format.as_str().map(str::to_owned))
                .unwrap_or_default(),
            id: post.public_id,
        })
        .collect())
}

/// A title for a post that has none: its first words.
pub fn short(text: &str) -> String {
    let line = list::excerpt(text);
    let mut start: String = line.chars().take(60).collect();
    if start.len() < line.len() {
        start.push('…');
    }

    start
}
