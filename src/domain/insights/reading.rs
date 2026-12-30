//! How far publications are read. Times are active reading time: the screen says nothing of
//! a hidden tab or of a page nobody touches for a while.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::filters::{self, Filters};
use super::{LINK, MIN_SEGMENT, small, suppress, today};
use crate::domain::posts::{content::Block, view};
use crate::domain::shared::{self, NUMBERS_MINUTES, Source};
use crate::models::{Post, ReadingSession, ViewEvent};

/// Words a minute an unhurried reader manages.
const WORDS_A_MINUTE: usize = 200;
/// Posts up to this many words are short, and up to the next one medium.
const SHORT: usize = 100;
const MEDIUM: usize = 300;
/// A visit still changing this lately is not yet called broken off.
const ONGOING_SECONDS: i64 = 120;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Length {
    pub key: String,
    pub visits: u64,
    pub depth: Option<u64>,
    pub finished: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Depth {
    pub visits: u64,
    /// Too few visits to say anything about them.
    pub enough: bool,
    /// Shares of the visits, in percent.
    pub middle: Option<u64>,
    pub finished: Option<u64>,
    /// Reached the end too fast to have read it, or by jumping there.
    pub skimmed: Option<u64>,
    pub interrupted: Option<u64>,
    /// Readers who finished on a later visit what they left before.
    pub after_return: Option<u64>,
    /// Seconds of active reading: what the length suggests, then what visits took.
    pub expected: Option<u64>,
    pub lower: Option<u64>,
    pub median: Option<u64>,
    pub upper: Option<u64>,
    pub first_chapter: Option<u64>,
    pub lengths: Vec<Length>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stop {
    /// The last block a visit that did not finish reached, counted from 1.
    pub block: u64,
    pub visits: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub returns: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parts {
    /// One publication was asked for, so its paragraphs and chapters can be told.
    pub single: bool,
    pub stops: Vec<Stop>,
    pub chapters: Vec<Chapter>,
    pub links_before: Option<u64>,
    pub links_after: Option<u64>,
}

fn words(post: &Post) -> usize {
    post.plain_text.split_whitespace().count()
}

async fn visits(posts: &[Post], filters: &Filters) -> laravel::Result<Vec<ReadingSession>> {
    if posts.is_empty() {
        return Ok(Vec::new());
    }
    let range = filters.range();
    let mut query = ReadingSession::query()
        .filter(ReadingSession::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .filter(ReadingSession::day.ge(range.from.to_string()))
        .filter(ReadingSession::day.le(range.to.to_string()));
    if !filters.source.is_empty() {
        query = query.filter(ReadingSession::source.eq(&filters.source));
    }

    query.get().await
}

fn percent(part: usize, whole: usize) -> Option<u64> {
    (whole as u64 >= MIN_SEGMENT).then(|| (part * 100 / whole) as u64)
}

/// The value a `share` of the way through the sorted list.
fn at(sorted: &[u64], share: usize) -> Option<u64> {
    sorted
        .get((sorted.len() * share / 100).min(sorted.len().saturating_sub(1)))
        .copied()
}

/// Read to the end: got there, and spent at least a third of the time the words ask for.
fn read_through(visit: &ReadingSession, words: usize) -> bool {
    let needed = (words * 60_000 / WORDS_A_MINUTE / 3) as i64;

    visit.finished && !visit.jumped && visit.active_ms >= needed
}

fn after_return(visits: &[ReadingSession], length: &BTreeMap<u64, usize>) -> u64 {
    let mut ordered: Vec<&ReadingSession> = visits.iter().collect();
    ordered.sort_by_key(|visit| (visit.created_at, visit.id));
    let mut left = BTreeSet::new();
    let mut came = BTreeSet::new();
    for visit in ordered {
        let Some(reader) = visit.reader_id else {
            continue;
        };
        let key = (reader, visit.post_id);
        if read_through(visit, length.get(&visit.post_id).copied().unwrap_or(0)) {
            if left.contains(&key) {
                came.insert(reader);
            }
        } else {
            left.insert(key);
        }
    }

    came.len() as u64
}

fn entry(kind: &str, filters: &Filters) -> laravel::Result<String> {
    Ok(format!(
        "insights:{kind}:{}:{}",
        today(),
        serde_json::to_string(filters)?
    ))
}

pub async fn depth(author: u64, filters: &Filters) -> laravel::Result<Depth> {
    shared::remember(
        author,
        &entry("depth", filters)?,
        &[Source::Insights(author)],
        NUMBERS_MINUTES,
        || async move {
            let posts = filters::scope(author, filters).await?;
            let length: BTreeMap<u64, usize> = posts.iter().map(|post| (post.id, words(post))).collect();
            let visits = visits(&posts, filters).await?;
            let all = visits.len();
            let enough = all as u64 >= MIN_SEGMENT;
            let of = |visit: &ReadingSession| length.get(&visit.post_id).copied().unwrap_or(0);
            let finished = visits.iter().filter(|visit| read_through(visit, of(visit))).count();
            let skimmed = visits
                .iter()
                .filter(|visit| visit.finished && !read_through(visit, of(visit)))
                .count();
            let settled = laravel::now().timestamp().as_second() - ONGOING_SECONDS;
            let interrupted = visits
                .iter()
                .filter(|visit| !visit.finished && visit.updated_at.as_second() <= settled)
                .count();
            let mut times: Vec<u64> = visits.iter().map(|visit| (visit.active_ms / 1000) as u64).collect();
            times.sort_unstable();
            let mut first: Vec<u64> = visits
                .iter()
                .filter_map(|visit| visit.first_heading_ms.map(|ms| (ms / 1000) as u64))
                .collect();
            first.sort_unstable();
            let expected = (enough).then(|| {
                visits
                    .iter()
                    .map(|visit| of(visit) * 60 / WORDS_A_MINUTE)
                    .sum::<usize>()
                    / all.max(1)
            });
            let lengths = [
                ("short", 0, SHORT),
                ("medium", SHORT + 1, MEDIUM),
                ("long", MEDIUM + 1, usize::MAX),
            ]
            .into_iter()
            .map(|(key, from, to)| {
                let own: Vec<&ReadingSession> =
                    visits.iter().filter(|visit| (from..=to).contains(&of(visit))).collect();
                let deep: u64 = own
                    .iter()
                    .map(|visit| (visit.deepest * 100 / visit.blocks.max(1)) as u64)
                    .sum();
                Length {
                    key: key.to_owned(),
                    visits: own.len() as u64,
                    depth: (own.len() as u64 >= MIN_SEGMENT).then(|| deep / own.len() as u64),
                    finished: percent(
                        own.iter().filter(|visit| read_through(visit, of(visit))).count(),
                        own.len(),
                    ),
                }
            })
            .filter(|length| length.visits > 0)
            .map(|mut length| {
                if small(length.visits) {
                    length.visits = 0;
                }
                length
            })
            .collect();
            let came = after_return(&visits, &length);

            Ok(Depth {
                visits: all as u64,
                enough,
                middle: percent(visits.iter().filter(|visit| visit.middle).count(), all),
                finished: percent(finished, all),
                skimmed: percent(skimmed, all),
                interrupted: percent(interrupted, all),
                after_return: (enough && !small(came)).then_some(came),
                expected: expected.map(|seconds| seconds as u64),
                lower: at(&times, 25).filter(|_| enough),
                median: at(&times, 50).filter(|_| enough),
                upper: at(&times, 75).filter(|_| enough),
                first_chapter: at(&first, 50).filter(|_| first.len() as u64 >= MIN_SEGMENT),
                lengths,
            })
        },
    )
    .await
}

pub async fn parts(author: u64, filters: &Filters) -> laravel::Result<Parts> {
    shared::remember(
        author,
        &entry("parts", filters)?,
        &[Source::Insights(author)],
        NUMBERS_MINUTES,
        || async move {
            let posts = filters::scope(author, filters).await?;
            let visits = visits(&posts, filters).await?;
            let single = !filters.post.is_empty() && posts.len() == 1;
            let enough = visits.len() as u64 >= MIN_SEGMENT;
            let mut stops = Vec::new();
            let mut chapters = Vec::new();
            if single && enough {
                let mut left: BTreeMap<u64, u64> = BTreeMap::new();
                for visit in visits.iter().filter(|visit| !visit.finished && visit.deepest > 0) {
                    *left.entry(visit.deepest as u64).or_default() += 1;
                }
                let shown = suppress(&left.values().copied().collect::<Vec<_>>());
                stops = left
                    .into_keys()
                    .zip(shown)
                    .map(|(block, visits)| Stop { block, visits })
                    .collect();
                let mut back: BTreeMap<u32, u64> = BTreeMap::new();
                for visit in &visits {
                    let returns: BTreeMap<u32, u64> = serde_json::from_str(&visit.returns).unwrap_or_default();
                    for (chapter, count) in returns {
                        *back.entry(chapter).or_default() += count;
                    }
                }
                chapters = view::source(&posts[0])
                    .await?
                    .into_iter()
                    .filter_map(|block| match block {
                        Block::Heading { text, .. } => Some(text),
                        _ => None,
                    })
                    .enumerate()
                    .map(|(number, title)| {
                        let count = back.get(&(number as u32)).copied().unwrap_or(0);
                        Chapter {
                            title,
                            returns: (!small(count)).then_some(count),
                        }
                    })
                    .collect();
            }
            let range = filters.range();
            let presses: Vec<ViewEvent> = if posts.is_empty() {
                Vec::new()
            } else {
                let mut query = ViewEvent::query()
                    .filter(ViewEvent::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
                    .filter(ViewEvent::kind.eq(LINK))
                    .filter(ViewEvent::day.ge(range.from.to_string()))
                    .filter(ViewEvent::day.le(range.to.to_string()));
                if !filters.source.is_empty() {
                    query = query.filter(ViewEvent::source.eq(&filters.source));
                }
                query.get().await?
            };
            let after = presses.iter().filter(|press| press.after_end).count() as u64;
            let shown = suppress(&[presses.len() as u64 - after, after]);

            Ok(Parts {
                single,
                stops,
                chapters,
                links_before: shown[0],
                links_after: shown[1],
            })
        },
    )
    .await
}
