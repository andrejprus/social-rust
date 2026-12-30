//! How many saw the author's publications. A reader is one signed-in account, counted once
//! over the whole period and every publication in it; guests cannot be told apart and are
//! counted as views only.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::filters::{self, Filters, Range};
use super::{ALL, LINK, MIN_SEGMENT, OPEN, SOURCES, date_of, days_before, small, suppress, today};
use crate::domain::shared::{self, NUMBERS_MINUTES, Source};
use crate::models::{DailyReach, Post, ViewEvent};

const LISTED: usize = 50;
/// The days before and after a pin that are compared.
const PIN_DAYS: i64 = 7;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Totals {
    pub impressions: u64,
    pub repeats: u64,
    pub opens: u64,
    /// Nothing where a narrowed view would leave too few to show.
    pub readers: Option<u64>,
    pub guests: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Overview {
    pub from: String,
    pub to: String,
    /// The period ends with a day that is not over.
    pub partial: bool,
    pub publications: usize,
    pub totals: Totals,
    pub previous: Option<Totals>,
    /// The readers of each publication added up, to set beside the readers counted once.
    pub summed: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Day {
    pub day: String,
    pub impressions: u64,
    /// Nothing where too few to show.
    pub readers: Option<u64>,
    pub partial: bool,
    /// How much the readers of closed days changed when late data came in.
    pub revised: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceRow {
    pub source: String,
    pub impressions: Option<u64>,
    pub readers: Option<u64>,
    pub opens: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Segment {
    pub key: String,
    pub readers: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Publication {
    pub id: String,
    pub excerpt: String,
    pub day: Option<String>,
    pub readers: Option<u64>,
    pub impressions: u64,
    pub repeats: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Details {
    pub daily: Vec<Day>,
    pub sources: Vec<SourceRow>,
    /// New and returning, followers and others, each a pair adding up to the readers.
    pub groups: Vec<Vec<Segment>>,
    pub publications: Vec<Publication>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pin {
    pub id: String,
    pub excerpt: String,
    pub day: String,
    /// Views a day, in tenths, before and after the pin.
    pub before: u64,
    pub after: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repeats {
    /// Views per reader, in tenths.
    pub frequency: Option<u64>,
    /// Readers who saw publications once, twice, three to five times and more often.
    pub distribution: Vec<Segment>,
    /// The usual time from the first to the second opening of a post.
    pub reopen_minutes: Option<u64>,
    /// Readers who came back to a post after it was corrected.
    pub after_edit: Option<u64>,
    pub edited: usize,
    pub pins: Vec<Pin>,
}

/// The views of `posts` within `range`, of the source asked for. Link presses are not views.
async fn views(posts: &[Post], range: Range, source: &str) -> laravel::Result<Vec<ViewEvent>> {
    if posts.is_empty() {
        return Ok(Vec::new());
    }
    let mut query = ViewEvent::query()
        .filter(ViewEvent::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .filter(ViewEvent::day.ge(range.from.to_string()))
        .filter(ViewEvent::day.le(range.to.to_string()))
        .filter(ViewEvent::kind.ne(LINK));
    if !source.is_empty() {
        query = query.filter(ViewEvent::source.eq(source));
    }

    query.get().await
}

fn readers(events: &[ViewEvent]) -> BTreeSet<u64> {
    events.iter().filter_map(|event| event.reader_id).collect()
}

fn totals(events: &[ViewEvent], narrowed: bool) -> Totals {
    let count = readers(events).len() as u64;

    Totals {
        impressions: events.len() as u64,
        repeats: events.iter().filter(|event| event.repeat).count() as u64,
        opens: events.iter().filter(|event| event.kind == OPEN).count() as u64,
        readers: (!(narrowed && small(count))).then_some(count),
        guests: events.iter().filter(|event| event.reader_id.is_none()).count() as u64,
    }
}

fn per_post(events: &[ViewEvent]) -> BTreeMap<u64, (u64, u64, BTreeSet<u64>)> {
    let mut found: BTreeMap<u64, (u64, u64, BTreeSet<u64>)> = BTreeMap::new();
    for event in events {
        let entry = found.entry(event.post_id).or_default();
        entry.0 += 1;
        entry.1 += u64::from(event.repeat);
        entry.2.extend(event.reader_id);
    }

    found
}

/// The cache entry of one report: the author reads it, under the filters asked for.
fn entry(kind: &str, filters: &Filters) -> laravel::Result<String> {
    Ok(format!(
        "insights:{kind}:{}:{}",
        today(),
        serde_json::to_string(filters)?
    ))
}

pub async fn overview(author: u64, filters: &Filters) -> laravel::Result<Overview> {
    shared::remember(
        author,
        &entry("overview", filters)?,
        &[Source::Insights(author)],
        NUMBERS_MINUTES,
        || async move {
            let posts = filters::scope(author, filters).await?;
            let range = filters.range();
            let narrowed = filters.narrowed();
            let events = views(&posts, range, &filters.source).await?;
            let previous = match filters.previous() {
                Some(before) => Some(totals(&views(&posts, before, &filters.source).await?, narrowed)),
                None => None,
            };
            // Left out where one publication's readers are not shown, or the sum would tell them.
            let each: Vec<u64> = per_post(&events)
                .values()
                .map(|(_, _, seen)| seen.len() as u64)
                .collect();
            let summed = (!each.iter().any(|&count| small(count))).then(|| each.iter().sum::<u64>());
            let totals = totals(&events, narrowed);

            Ok(Overview {
                from: range.from.to_string(),
                to: range.to.to_string(),
                partial: range.to == today(),
                publications: posts.len(),
                summed: totals.readers.and(summed),
                totals,
                previous,
            })
        },
    )
    .await
}

/// What late data changed in days already closed, per day.
async fn revisions(posts: &[Post], range: Range, source: &str) -> laravel::Result<BTreeMap<String, i64>> {
    if posts.is_empty() {
        return Ok(BTreeMap::new());
    }
    let rows: Vec<DailyReach> = DailyReach::query()
        .filter(DailyReach::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .filter(DailyReach::day.ge(range.from.to_string()))
        .filter(DailyReach::day.le(range.to.to_string()))
        .filter(DailyReach::source.eq(if source.is_empty() { ALL } else { source }))
        .get()
        .await?;
    let mut changed = BTreeMap::new();
    for row in rows {
        if let (Some(_), Some(closed)) = (row.revised_at, row.closed_readers) {
            *changed.entry(row.day).or_default() += row.readers - closed;
        }
    }

    Ok(changed)
}

fn daily(events: &[ViewEvent], range: Range, revised: &BTreeMap<String, i64>) -> Vec<Day> {
    let mut days: BTreeMap<&str, (u64, BTreeSet<u64>)> = BTreeMap::new();
    for event in events {
        let entry = days.entry(event.day.as_str()).or_default();
        entry.0 += 1;
        entry.1.extend(event.reader_id);
    }
    let today = today();

    (0..range.days())
        .rev()
        .map(|back| days_before(range.to, back))
        .map(|date| {
            let day = date.to_string();
            let (impressions, seen) = days
                .get(day.as_str())
                .map_or((0, 0), |(views, seen)| (*views, seen.len() as u64));
            Day {
                partial: date == today,
                // A change of a hidden number would say something of it.
                revised: revised.get(&day).copied().filter(|_| !small(seen)).unwrap_or(0),
                day,
                impressions,
                readers: (!small(seen)).then_some(seen),
            }
        })
        .collect()
}

/// Every source, a small one hidden whole, and never only one of them.
fn sources(events: &[ViewEvent]) -> Vec<SourceRow> {
    let found: Vec<(&str, u64, u64, u64, u64)> = SOURCES
        .iter()
        .map(|source| {
            let own: Vec<&ViewEvent> = events.iter().filter(|event| event.source == *source).collect();
            let seen: BTreeSet<u64> = own.iter().filter_map(|event| event.reader_id).collect();
            let guests = own.iter().filter(|event| event.reader_id.is_none()).count() as u64;
            (
                *source,
                own.len() as u64,
                seen.len() as u64,
                own.iter().filter(|event| event.kind == OPEN).count() as u64,
                // Who at most stands behind the row, a guest's view as one somebody.
                seen.len() as u64 + guests,
            )
        })
        .filter(|row| row.1 > 0)
        .collect();
    let shown = suppress(&found.iter().map(|row| row.4).collect::<Vec<_>>());

    found
        .into_iter()
        .zip(shown)
        .map(|((source, impressions, seen, opens, _), shown)| SourceRow {
            source: source.to_owned(),
            impressions: shown.map(|_| impressions),
            readers: shown.filter(|_| !small(seen)).map(|_| seen),
            opens: shown.filter(|_| !small(opens)).map(|_| opens),
        })
        .collect()
}

fn pair(first: (&str, u64), second: (&str, u64)) -> Vec<Segment> {
    [first.0, second.0]
        .into_iter()
        .zip(suppress(&[first.1, second.1]))
        .map(|(key, readers)| Segment {
            key: key.to_owned(),
            readers,
        })
        .collect()
}

/// Which of `seen` had met anything of this author before the period.
async fn known(author: u64, seen: &BTreeSet<u64>, range: Range) -> laravel::Result<BTreeSet<u64>> {
    let posts = filters::publications(author).await?;
    if posts.is_empty() || seen.is_empty() {
        return Ok(BTreeSet::new());
    }
    let earlier: Vec<ViewEvent> = ViewEvent::query()
        .filter(ViewEvent::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .filter(ViewEvent::reader_id.is_in(seen.iter().map(|&reader| Some(reader)).collect::<Vec<_>>()))
        .filter(ViewEvent::day.lt(range.from.to_string()))
        .get()
        .await?;

    Ok(readers(&earlier))
}

pub async fn details(author: u64, filters: &Filters) -> laravel::Result<Details> {
    shared::remember(
        author,
        &entry("details", filters)?,
        &[Source::Insights(author)],
        NUMBERS_MINUTES,
        || async move {
            let posts = filters::scope(author, filters).await?;
            let range = filters.range();
            let events = views(&posts, range, &filters.source).await?;
            let seen = readers(&events);
            let returning = known(author, &seen, range).await?.len() as u64;
            // A reader counts as a follower if they followed at any view of the period.
            let followers = events
                .iter()
                .filter(|event| event.follower)
                .filter_map(|event| event.reader_id)
                .collect::<BTreeSet<_>>()
                .len() as u64;
            let all = seen.len() as u64;
            let counted = per_post(&events);
            let mut publications: Vec<Publication> = posts
                .iter()
                .map(|post| {
                    let (impressions, repeats, seen) = counted
                        .get(&post.id)
                        .map_or((0, 0, 0), |(views, again, seen)| (*views, *again, seen.len() as u64));
                    Publication {
                        id: post.public_id.clone(),
                        excerpt: filters::short(&post.plain_text),
                        day: post.published_at.map(|at| date_of(at).to_string()),
                        readers: Some(seen),
                        impressions,
                        repeats,
                    }
                })
                .collect();
            // Over all of them, before the list is cut.
            let shown = suppress(
                &publications
                    .iter()
                    .map(|post| post.readers.unwrap_or(0))
                    .collect::<Vec<_>>(),
            );
            for (post, readers) in publications.iter_mut().zip(shown) {
                post.readers = readers;
            }
            publications.sort_by_key(|post| std::cmp::Reverse(post.impressions));
            publications.truncate(LISTED);

            Ok(Details {
                daily: daily(&events, range, &revisions(&posts, range, &filters.source).await?),
                sources: sources(&events),
                groups: if all == 0 {
                    Vec::new()
                } else {
                    vec![
                        pair(("new", all - returning), ("returning", returning)),
                        pair(("followers", followers), ("outside", all - followers)),
                    ]
                },
                publications,
            })
        },
    )
    .await
}

fn median(mut values: Vec<i64>) -> Option<i64> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

/// Views a day, in tenths, over the days from `from` to `to` that have passed.
fn a_day(events: &[&ViewEvent], range: Range) -> u64 {
    let days = range.days().max(1) as u64;

    events.iter().filter(|event| range.holds(&event.day)).count() as u64 * 10 / days
}

async fn pins(posts: &[Post]) -> laravel::Result<Vec<Pin>> {
    let mut found = Vec::new();
    for post in posts {
        let Some(at) = post.pinned_at else {
            continue;
        };
        let day = date_of(at);
        let around = Range {
            from: days_before(day, PIN_DAYS),
            to: days_before(day, -PIN_DAYS).min(today()),
        };
        let events = views(std::slice::from_ref(post), around, "").await?;
        let events: Vec<&ViewEvent> = events.iter().collect();
        // Counting starts with the publication, not with days it did not exist.
        let born = post.published_at.map_or(around.from, date_of);
        let before = Range {
            from: around.from.max(born),
            to: days_before(day, 1),
        };
        found.push(Pin {
            id: post.public_id.clone(),
            excerpt: filters::short(&post.plain_text),
            day: day.to_string(),
            before: if before.from <= before.to {
                a_day(&events, before)
            } else {
                0
            },
            after: a_day(
                &events,
                Range {
                    from: day,
                    to: around.to.max(day),
                },
            ),
        });
    }

    Ok(found)
}

pub async fn repeats(author: u64, filters: &Filters) -> laravel::Result<Repeats> {
    shared::remember(
        author,
        &entry("repeats", filters)?,
        &[Source::Insights(author)],
        NUMBERS_MINUTES,
        || async move {
            let posts = filters::scope(author, filters).await?;
            let mut events = views(&posts, filters.range(), &filters.source).await?;
            events.sort_by_key(|event| (event.occurred_at, event.id));
            let mut per_reader: BTreeMap<u64, u64> = BTreeMap::new();
            let mut opened: BTreeMap<(u64, u64), Vec<i64>> = BTreeMap::new();
            for event in &events {
                let Some(reader) = event.reader_id else {
                    continue;
                };
                *per_reader.entry(reader).or_default() += 1;
                if event.kind == OPEN {
                    opened
                        .entry((reader, event.post_id))
                        .or_default()
                        .push(event.occurred_at.as_second());
                }
            }
            let bucket = |from: u64, to: u64| {
                per_reader
                    .values()
                    .filter(|&&views| views >= from && views <= to)
                    .count() as u64
            };
            let buckets = [bucket(1, 1), bucket(2, 2), bucket(3, 5), bucket(6, u64::MAX)];
            let all = per_reader.len() as u64;
            let views: u64 = per_reader.values().sum();
            let reopened: Vec<i64> = opened
                .values()
                .filter_map(|times| times.get(1).map(|second| (second - times[0]) / 60))
                .collect();
            let edited: BTreeMap<u64, i64> = posts
                .iter()
                .filter_map(|post| post.edited_at.map(|at| (post.id, at.as_second())))
                .collect();
            let back = edited
                .iter()
                .flat_map(|(&post, &at)| {
                    let of_post = |later: bool| {
                        events
                            .iter()
                            .filter(move |event| event.post_id == post && (event.occurred_at.as_second() > at) == later)
                            .filter_map(|event| event.reader_id)
                            .collect::<BTreeSet<_>>()
                    };
                    of_post(false).intersection(&of_post(true)).copied().collect::<Vec<_>>()
                })
                .collect::<BTreeSet<_>>()
                .len() as u64;

            Ok(Repeats {
                frequency: (all >= MIN_SEGMENT).then(|| views * 10 / all),
                distribution: ["once", "twice", "several", "often"]
                    .into_iter()
                    .zip(suppress(&buckets))
                    .filter(|_| all > 0)
                    .map(|(key, readers)| Segment {
                        key: key.to_owned(),
                        readers,
                    })
                    .collect(),
                reopen_minutes: (reopened.len() as u64 >= MIN_SEGMENT)
                    .then(|| median(reopened).map(|minutes| minutes.max(0) as u64))
                    .flatten(),
                after_edit: (!small(back)).then_some(back),
                edited: edited.len(),
                pins: pins(&posts).await?,
            })
        },
    )
    .await
}
