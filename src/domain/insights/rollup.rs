//! The daily numbers, always worked out afresh from the views, so that running it twice or
//! late data cannot count anything double.

use std::collections::{BTreeMap, BTreeSet};

use laravel::cache;
use laravel::model::{create, update};
use laravel::time::ToSpan;

use super::{ALL, KEEP_DAYS, LINK, OPEN, days_before, today};
use crate::domain::shared::{self, Source};
use crate::models::{DailyReach, Post, ReadingSession, ViewEvent};

/// A busy post is worked out at most this often as views arrive; the schedule does the rest.
const PAUSE_SECONDS: i64 = 20;

/// Works out the days just touched, unless that was done a moment ago.
pub async fn soon(touched: Vec<(u64, String)>) -> laravel::Result<()> {
    for (post, day) in touched.into_iter().collect::<BTreeSet<_>>() {
        if cache::add(&format!("insights:rolled:{post}:{day}"), true, PAUSE_SECONDS.seconds()).await? {
            roll(post, &day).await?;
        }
    }

    Ok(())
}

#[derive(Default)]
struct Sum {
    impressions: i64,
    repeats: i64,
    opens: i64,
    guests: i64,
    readers: BTreeSet<u64>,
    outside: BTreeSet<u64>,
}

impl Sum {
    fn add(&mut self, event: &ViewEvent) {
        self.impressions += 1;
        self.repeats += i64::from(event.repeat);
        self.opens += i64::from(event.kind == OPEN);
        match event.reader_id {
            Some(reader) => {
                self.readers.insert(reader);
                if !event.follower {
                    self.outside.insert(reader);
                }
            }
            None => self.guests += 1,
        }
    }
}

/// Works out one day of one post, per source and in all.
pub async fn roll(post_id: u64, day: &str) -> laravel::Result<()> {
    let events: Vec<ViewEvent> = ViewEvent::query()
        .filter(ViewEvent::post_id.eq(post_id))
        .filter(ViewEvent::day.eq(day))
        .get()
        .await?;
    let mut sums: BTreeMap<String, Sum> = BTreeMap::new();
    for event in events.iter().filter(|event| event.kind != LINK) {
        sums.entry(ALL.to_owned()).or_default().add(event);
        sums.entry(event.source.clone()).or_default().add(event);
    }
    let complete = day < today().to_string().as_str();
    let now = laravel::now().timestamp();
    for (source, sum) in sums {
        let readers = sum.readers.len() as i64;
        let outside = sum.outside.len() as i64;
        let kept = DailyReach::query()
            .filter(DailyReach::post_id.eq(post_id))
            .filter(DailyReach::day.eq(day))
            .filter(DailyReach::source.eq(&source))
            .first()
            .await?;
        match kept {
            Some(mut row) => {
                let changed = row.complete && row.readers != readers;
                update!(row {
                    impressions: sum.impressions,
                    repeats: sum.repeats,
                    opens: sum.opens,
                    readers: readers,
                    guests: sum.guests,
                    outside: outside,
                    complete: complete,
                    closed_readers: row.closed_readers.or(complete.then_some(readers)),
                    revised_at: if changed { Some(now) } else { row.revised_at },
                })
                .await?;
            }
            None => {
                create!(DailyReach {
                    post_id: post_id,
                    day: day,
                    source: source,
                    impressions: sum.impressions,
                    repeats: sum.repeats,
                    opens: sum.opens,
                    readers: readers,
                    guests: sum.guests,
                    outside: outside,
                    complete: complete,
                    closed_readers: complete.then_some(readers),
                })
                .await?;
            }
        }
    }
    let ids: Vec<u64> = events
        .iter()
        .filter(|event| !event.counted)
        .map(|event| event.id)
        .collect();
    if !ids.is_empty() {
        update!(ViewEvent::query().filter(ViewEvent::id.is_in(ids)) { counted: true }).await?;
    }
    if let Some(post) = Post::find(post_id).await? {
        shared::changed(Source::Insights(post.author_id)).await?;
    }

    Ok(())
}

/// Works out every day with views not yet counted and every day that has ended since it was
/// last worked out. Returns how many days.
pub async fn pending() -> laravel::Result<usize> {
    let mut due: BTreeSet<(u64, String)> = ViewEvent::query()
        .filter(ViewEvent::counted.eq(false))
        .get()
        .await?
        .into_iter()
        .map(|event| (event.post_id, event.day))
        .collect();
    let open: Vec<DailyReach> = DailyReach::query()
        .filter(DailyReach::complete.eq(false))
        .filter(DailyReach::day.lt(today().to_string()))
        .get()
        .await?;
    due.extend(open.into_iter().map(|row| (row.post_id, row.day)));
    for (post, day) in &due {
        roll(*post, day).await?;
    }

    Ok(due.len())
}

/// Removes views and visits kept long enough. The daily numbers stay.
pub async fn prune() -> laravel::Result<u64> {
    let oldest = days_before(today(), KEEP_DAYS).to_string();
    let events = ViewEvent::query().filter(ViewEvent::day.lt(&oldest)).delete().await?;
    let visits = ReadingSession::query()
        .filter(ReadingSession::day.lt(&oldest))
        .delete()
        .await?;

    Ok(events + visits)
}
