//! What a reader changes about their sources. Every row is the reader's own, repeating a
//! change makes no second one, and the person kept out of a feed is never told.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use super::{EVERY_TAB, Tab};
use crate::domain::privacy::profile::may_see_card;
use crate::domain::shared::{self, Source};
use crate::domain::{blocking, follows, friends, onboarding};
use crate::models::{FeedSubscription, Follow, FollowStatus, Mute, User};

/// The longest private note on a mute.
pub const MAX_REASON: usize = 200;
/// The most favourites one reader keeps.
pub const MAX_FAVES: usize = 100;
/// Follows and topics younger than this can be taken back as accidental.
pub const ACCIDENTAL_DAYS: i64 = 7;
/// The ways of adding a source that are easy to do without meaning it.
pub const ACCIDENTAL_VIA: [&str; 2] = ["suggestion", "starter_set"];

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// A month from `moment`, as days: a month's length should not decide how long one is quiet.
fn month_after(moment: Timestamp) -> Timestamp {
    moment + (30 * 24).hours()
}

/// An account the reader has anything to do with, or may look at. Anybody else is the same as
/// no account at all.
async fn known(reader: u64, author: u64) -> laravel::Result<bool> {
    if reader == author || blocking::between(reader, author).await? {
        return Ok(false);
    }
    if friends::are_friends(reader, author).await?
        || follows::find(reader, author)
            .await?
            .is_some_and(|row| row.status == FollowStatus::Active)
    {
        return Ok(true);
    }

    match User::find(author).await? {
        Some(user) => may_see_card(&user, Some(reader)).await,
        None => Ok(false),
    }
}

/// How long a source is to stay out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Month,
    UntilResumed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Muted {
    Done,
    /// No such source for this reader.
    NotFound,
    /// No such feed.
    UnknownTab,
}

/// Keeps a source out of one feed or all of them. Sent again, the same row takes the new end.
pub async fn mute(
    reader: u64,
    kind: &str,
    key: &str,
    tab: &str,
    length: Length,
    reason: &str,
) -> laravel::Result<Muted> {
    if tab != EVERY_TAB && Tab::parse(tab).is_none() {
        return Ok(Muted::UnknownTab);
    }
    let found = match kind {
        "author" => match key.parse::<u64>() {
            Ok(author) => known(reader, author).await?,
            Err(_) => false,
        },
        "topic" => onboarding::offered_interests().iter().any(|topic| topic == key),
        _ => false,
    };
    if !found {
        return Ok(Muted::NotFound);
    }
    let until = (length == Length::Month).then(|| month_after(now()));
    let reason: String = reason.trim().chars().take(MAX_REASON).collect();
    db::transaction(async |_| {
        shared::changed(Source::Graph).await?;
        let mut row = Mute::first_or_create(
            Mute::user_id.eq(reader) & Mute::kind.eq(kind) & Mute::key.eq(key) & col("mutes.tab").eq(tab.to_owned()),
            create!(Mute {
                user_id: reader,
                kind: kind.to_owned(),
                key: key.to_owned(),
                tab: tab.to_owned(),
                reason: reason.clone(),
            }),
        )
        .await?;
        update!(row {
            until_at: until,
            reason: reason.clone(),
        })
        .await?;

        Ok(Muted::Done)
    })
    .await
}

async fn own_mute(reader: u64, id: u64) -> laravel::Result<Option<Mute>> {
    Mute::first_where(Mute::id.eq(id) & Mute::user_id.eq(reader)).await
}

/// One more month of quiet, counted from the end that was set. A mute without an end stays
/// without one. `false` where the reader has no such mute.
pub async fn extend(reader: u64, id: u64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        shared::changed(Source::Graph).await?;
        let Some(mut row) = own_mute(reader, id).await? else {
            return Ok(false);
        };
        if let Some(until) = row.until_at {
            let until = month_after(until.max(now()));
            update!(row { until_at: Some(until) }).await?;
        }

        Ok(true)
    })
    .await
}

/// Ends a mute before its time.
pub async fn resume(reader: u64, id: u64) -> laravel::Result<bool> {
    let Some(row) = own_mute(reader, id).await? else {
        return Ok(false);
    };
    row.delete().await?;

    shared::changed(Source::Graph).await?;
    Ok(true)
}

/// Subscribes to a public topic of the portal. `false` where there is no such topic.
pub async fn subscribe(reader: u64, topic: &str, via: &str) -> laravel::Result<bool> {
    if !onboarding::offered_interests().iter().any(|offered| offered == topic) {
        return Ok(false);
    }
    let via = follows::VIA.into_iter().find(|known| *known == via).unwrap_or("manual");
    let done = FeedSubscription::first_or_create(
        FeedSubscription::user_id.eq(reader)
            & FeedSubscription::kind.eq("topic")
            & col("feed_subscriptions.key").eq(topic.to_owned()),
        create!(FeedSubscription {
            user_id: reader,
            kind: "topic".to_owned(),
            key: topic.to_owned(),
            via: via.to_owned(),
        }),
    )
    .await;
    shared::changed(Source::Graph).await?;
    match done {
        // The same button pressed twice at once.
        Err(error) if db::is_unique_violation(&error) => Ok(true),
        other => other.map(|_| true),
    }
}

/// Stops following these authors and topics, and no others. Returns how many went.
pub async fn unsubscribe(reader: u64, authors: &[u64], topics: &[String]) -> laravel::Result<u64> {
    let mut gone = follows::unfollow(reader, authors).await?;
    if !topics.is_empty() {
        let rows = FeedSubscription::query()
            .filter(FeedSubscription::user_id.eq(reader) & FeedSubscription::kind.eq("topic"))
            .filter(col("feed_subscriptions.key").is_in(topics.to_vec()))
            .get()
            .await?;
        for row in rows.into_iter() {
            row.delete().await?;
            gone += 1;
        }
    }

    shared::changed(Source::Graph).await?;
    Ok(gone)
}

/// Makes `authors`, in this order, the favourites; everybody else is none. `false`, and
/// nothing changed, where one of them is not followed by the reader.
pub async fn set_faves(reader: u64, authors: &[u64]) -> laravel::Result<bool> {
    let mut wanted: Vec<u64> = Vec::new();
    for author in authors {
        if !wanted.contains(author) {
            wanted.push(*author);
        }
    }
    if wanted.len() > MAX_FAVES {
        return Ok(false);
    }
    db::transaction(async |_| {
        shared::changed(Source::Graph).await?;
        let rows = Follow::query()
            .filter(Follow::follower_id.eq(reader) & Follow::status.eq(FollowStatus::Active))
            .get()
            .await?;
        if wanted
            .iter()
            .any(|author| !rows.iter().any(|row| row.followed_id == *author))
        {
            return Ok(false);
        }
        for mut row in rows.into_iter() {
            let rank = wanted
                .iter()
                .position(|author| *author == row.followed_id)
                .map_or(0, |at| at as i64 + 1);
            if row.fave_rank != rank {
                update!(row { fave_rank: rank }).await?;
            }
        }

        Ok(true)
    })
    .await
}

/// The follows and topics added lately from a suggestion or a set.
pub async fn accidental(reader: u64) -> laravel::Result<(Vec<Follow>, Vec<FeedSubscription>)> {
    let since = now() - (ACCIDENTAL_DAYS * 24).hours();
    let follows = Follow::query()
        .filter(Follow::follower_id.eq(reader) & Follow::status.ne(FollowStatus::Declined))
        .filter(col("follows.via").is_in(ACCIDENTAL_VIA.to_vec()))
        .filter(col("follows.created_at").gt(since))
        .get()
        .await?
        .into_iter()
        .collect();
    let topics = FeedSubscription::query()
        .filter(FeedSubscription::user_id.eq(reader))
        .filter(col("feed_subscriptions.via").is_in(ACCIDENTAL_VIA.to_vec()))
        .filter(col("feed_subscriptions.created_at").gt(since))
        .get()
        .await?
        .into_iter()
        .collect();

    Ok((follows, topics))
}

/// Takes back what `accidental` lists, leaving everything chosen on purpose.
pub async fn undo_accidental(reader: u64) -> laravel::Result<u64> {
    let (rows, topics) = accidental(reader).await?;
    let authors: Vec<u64> = rows.iter().map(|row| row.followed_id).collect();
    let topics: Vec<String> = topics.into_iter().map(|row| row.key).collect();

    unsubscribe(reader, &authors, &topics).await
}
