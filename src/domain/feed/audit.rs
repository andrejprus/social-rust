//! The reader's sources at a glance: who and what they are, when the quiet ones come back and
//! which of them are worth another thought. Everything counted here is counted over what the
//! reader may read.

use std::collections::{BTreeMap, BTreeSet};

use laravel::db::{self, col};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::scope::{Scope, subscribed_topics};
use super::{EVERY_TAB, manage, prefs};
use crate::domain::follows;
use crate::domain::friends::{self, PersonSummary};
use crate::domain::onboarding;
use crate::domain::posts::audience;
use crate::domain::privacy::profile::may_see_card;
use crate::models::{FeedRead, Follow, FollowStatus, Mute, Post, User};

/// The most people the sources screen lists.
const MAX_PEOPLE: usize = 200;
/// A source that wrote nothing for this long is called silent.
const SILENT_DAYS: i64 = 90;
/// Two sources sharing this many addresses look like one channel twice.
const SAME_ADDRESSES: usize = 2;
/// The weeks two authors are compared over.
const WEEKS: i64 = 8;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quiet {
    pub id: u64,
    pub tab: String,
    pub until: Option<Timestamp>,
    pub reason: String,
}

impl From<&Mute> for Quiet {
    fn from(mute: &Mute) -> Self {
        Self {
            id: mute.id,
            tab: mute.tab.clone(),
            until: mute.until_at,
            reason: mute.reason.clone(),
        }
    }
}

/// A person the feed draws from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub person: PersonSummary,
    pub following: bool,
    pub friend: bool,
    /// 1 is the first favourite, 0 none.
    pub fave_rank: i64,
    /// The day a paused follow comes back by itself.
    pub paused_until: Option<Date>,
    pub paused: bool,
    pub mutes: Vec<Quiet>,
}

async fn friend_ids(reader: u64) -> laravel::Result<Vec<u64>> {
    Ok(User::query()
        .filter(friends::ids_condition("users.id", reader))
        .filter(follows::around("users.id", reader))
        .order_by(User::name)
        .limit(MAX_PEOPLE as u64)
        .get()
        .await?
        .iter()
        .map(|user| user.id)
        .collect())
}

/// These people as far as the reader may still see them: whoever closed their card or blocked
/// the reader is not named, not even by a list the reader made earlier.
async fn visible(reader: u64, ids: &[u64]) -> laravel::Result<Vec<PersonSummary>> {
    let mut open = Vec::new();
    for user in User::query()
        .filter(User::id.is_in(ids.to_vec()))
        .get()
        .await?
        .into_iter()
    {
        if may_see_card(&user, Some(reader)).await? {
            open.push(user.id);
        }
    }

    friends::summaries(reader, &open).await
}

/// Followed authors and friends, favourites first in their order, the rest by name.
pub async fn people(scope: &Scope) -> laravel::Result<Vec<Source>> {
    let friends_of_reader = friend_ids(scope.viewer).await?;
    // Favourites first, so that the longest list still holds every one of them.
    let mut favourites: Vec<&Follow> = scope.follows.iter().filter(|row| row.fave_rank > 0).collect();
    favourites.sort_by_key(|row| row.fave_rank);
    let mut listed = BTreeSet::new();
    let ids: Vec<u64> = favourites
        .into_iter()
        .chain(scope.follows.iter())
        .map(|row| row.followed_id)
        .chain(friends_of_reader.iter().copied())
        .filter(|id| listed.insert(*id))
        .take(MAX_PEOPLE)
        .collect();
    let mut found: Vec<Source> = friends::summaries(scope.viewer, &ids)
        .await?
        .into_iter()
        .map(|person| {
            let follow = scope.follows.iter().find(|row| row.followed_id == person.id);
            let key = person.id.to_string();

            Source {
                following: follow.is_some(),
                friend: friends_of_reader.contains(&person.id),
                fave_rank: follow.map_or(0, |row| row.fave_rank),
                paused: follow.is_some_and(follows::is_paused),
                paused_until: follow
                    .filter(|row| follows::is_paused(row))
                    .and_then(|row| row.paused_until),
                mutes: scope
                    .mutes
                    .iter()
                    .filter(|mute| mute.kind == "author" && mute.key == key)
                    .map(Quiet::from)
                    .collect(),
                person,
            }
        })
        .collect();
    found.sort_by_key(|source| {
        (
            if source.fave_rank > 0 {
                source.fave_rank
            } else {
                i64::MAX
            },
            source.person.name.to_lowercase(),
        )
    });

    Ok(found)
}

#[derive(Debug, Serialize)]
pub struct Topic {
    pub key: String,
    pub followed: bool,
    pub mutes: Vec<Quiet>,
}

/// Every public topic of the portal, with what the reader did about it.
pub async fn topics(scope: &Scope) -> laravel::Result<Vec<Topic>> {
    let followed = subscribed_topics(scope.viewer).await?;

    Ok(onboarding::offered_interests()
        .into_iter()
        .map(|key| Topic {
            followed: followed.contains(&key),
            mutes: scope
                .mutes
                .iter()
                .filter(|mute| mute.kind == "topic" && mute.key == key)
                .map(Quiet::from)
                .collect(),
            key,
        })
        .collect())
}

/// A source that is out for now and the day it comes back.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Return {
    pub date: String,
    /// The mute to end or to extend; absent for a paused follow.
    pub mute: Option<u64>,
    /// The author of a paused follow or of a mute.
    pub author: Option<u64>,
    pub name: Option<String>,
    pub topic: Option<String>,
    pub tab: String,
}

fn day(moment: Timestamp, zone: &str) -> String {
    moment
        .in_tz(zone)
        .or_else(|_| moment.in_tz("UTC"))
        .map(|zoned| zoned.date().to_string())
        .unwrap_or_default()
}

/// When the quiet sources come back, soonest first. Those without an end are not on it.
pub async fn returns(scope: &Scope) -> laravel::Result<Vec<Return>> {
    let authors: Vec<u64> = scope
        .mutes
        .iter()
        .filter(|mute| mute.kind == "author" && mute.until_at.is_some())
        .filter_map(|mute| mute.key.parse().ok())
        .chain(
            scope
                .follows
                .iter()
                .filter(|row| follows::is_paused(row) && row.paused_until.is_some())
                .map(|row| row.followed_id),
        )
        .collect();
    let names = visible(scope.viewer, &authors).await?;
    let zone = prefs::zone(scope.viewer).await?;
    let name = |id: u64| {
        names
            .iter()
            .find(|person| person.id == id)
            .map(|person| person.name.clone())
    };
    let mut found = Vec::new();
    for mute in &scope.mutes {
        let Some(until) = mute.until_at else {
            continue;
        };
        let author = mute.key.parse::<u64>().ok().filter(|_| mute.kind == "author");
        let name = author.and_then(name);
        // Somebody the reader cannot see any more is not named.
        if author.is_some() && name.is_none() {
            continue;
        }
        found.push(Return {
            date: day(until, &zone),
            mute: Some(mute.id),
            author,
            name,
            topic: (mute.kind == "topic").then(|| mute.key.clone()),
            tab: mute.tab.clone(),
        });
    }
    for row in &scope.follows {
        if let Some(until) = row.paused_until.filter(|_| follows::is_paused(row))
            && let Some(name) = name(row.followed_id)
        {
            found.push(Return {
                date: until.to_string(),
                mute: None,
                author: Some(row.followed_id),
                name: Some(name),
                topic: None,
                tab: EVERY_TAB.to_owned(),
            });
        }
    }
    found.sort_by(|one, other| one.date.cmp(&other.date));

    Ok(found)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Silent {
    pub person: PersonSummary,
    /// Only a follow can be ended from here.
    pub following: bool,
    /// Nothing where the reader never could read a post of theirs.
    pub last_post_at: Option<Timestamp>,
}

#[derive(Debug, Serialize)]
pub struct Unseen {
    pub person: PersonSummary,
    pub following: bool,
}

#[derive(Debug, Serialize)]
pub struct Duplicate {
    pub first: PersonSummary,
    pub second: PersonSummary,
    /// The addresses both posted about.
    pub shared: usize,
}

/// A follow whose author the reader may not read any more. Nobody is named: saying who would
/// tell what they did.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lost {
    pub author: u64,
    pub since: Option<Timestamp>,
}

#[derive(Debug, Serialize)]
pub struct Audit {
    pub silent: Vec<Silent>,
    pub unseen: Vec<Unseen>,
    pub duplicates: Vec<Duplicate>,
    pub lost: Vec<Lost>,
}

fn readable(reader: u64) -> db::Condition {
    audience::readable_by(Some(reader))
        & col("posts.stage").eq("published")
        & (col("posts.announce_at").is_null() | col("posts.announce_at").le(now()))
}

async fn lost(scope: &Scope) -> laravel::Result<Vec<Lost>> {
    let rows = Follow::query()
        .filter(Follow::follower_id.eq(scope.viewer) & Follow::status.eq(FollowStatus::Active))
        .get()
        .await?;

    Ok(rows
        .iter()
        .filter(|row| !scope.follows.iter().any(|open| open.id == row.id))
        .map(|row| Lost {
            author: row.followed_id,
            since: row.started_at,
        })
        .collect())
}

pub async fn audit(scope: &Scope) -> laravel::Result<Audit> {
    let reader = scope.viewer;
    let people: Vec<PersonSummary> = people(scope).await?.into_iter().map(|source| source.person).collect();
    let quiet_since = now() - (SILENT_DAYS * 24).hours();
    let followed = |id: u64| scope.follows.iter().any(|row| row.followed_id == id);
    let mut silent = Vec::new();
    let mut unseen = Vec::new();
    let mut addresses: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    for person in &people {
        let recent = Post::query()
            .filter(readable(reader) & col("posts.author_id").eq(person.id))
            .order_by(Post::published_at.desc())
            .limit(50)
            .get()
            .await?;
        let last = recent.iter().find_map(|post| post.published_at);
        if last.is_none_or(|at| at < quiet_since) {
            silent.push(Silent {
                person: person.clone(),
                following: followed(person.id),
                last_post_at: last,
            });
            continue;
        }
        // Any post of theirs ever seen counts, however far back it is.
        let looked = FeedRead::query()
            .filter(FeedRead::user_id.eq(reader))
            .filter(
                col("feed_reads.post_id").is_in(
                    db::table("posts")
                        .select(["id"])
                        .filter(col("posts.author_id").eq(person.id)),
                ),
            )
            .exists()
            .await?;
        if !looked {
            unseen.push(Unseen {
                person: person.clone(),
                following: followed(person.id),
            });
        }
        for post in recent.iter() {
            if let Some(address) = &post.canonical_url {
                addresses.entry(address.clone()).or_default().insert(person.id);
            }
        }
    }
    let mut pairs: BTreeMap<(u64, u64), usize> = BTreeMap::new();
    for authors in addresses.values() {
        let authors: Vec<u64> = authors.iter().copied().collect();
        for (at, first) in authors.iter().enumerate() {
            for second in &authors[at + 1..] {
                *pairs.entry((*first, *second)).or_default() += 1;
            }
        }
    }
    let person = |id: u64| people.iter().find(|person| person.id == id).cloned();
    let duplicates = pairs
        .into_iter()
        .filter(|(_, shared)| *shared >= SAME_ADDRESSES)
        .filter_map(|((first, second), shared)| {
            Some(Duplicate {
                first: person(first)?,
                second: person(second)?,
                shared,
            })
        })
        .collect();

    Ok(Audit {
        silent,
        unseen,
        duplicates,
        lost: lost(scope).await?,
    })
}

#[derive(Debug, Serialize)]
pub struct Week {
    /// The first day of the seven.
    pub from: String,
    pub first: u64,
    pub second: u64,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub first: PersonSummary,
    pub second: PersonSummary,
    /// Newest week first.
    pub weeks: Vec<Week>,
}

/// How often two of the reader's sources wrote, week by week. `None` unless both are sources.
pub async fn compare(scope: &Scope, first: u64, second: u64) -> laravel::Result<Option<Comparison>> {
    let people = people(scope).await?;
    let found = |id: u64| {
        people
            .iter()
            .find(|source| source.person.id == id)
            .map(|source| source.person.clone())
    };
    let (Some(one), Some(other)) = (found(first), found(second)) else {
        return Ok(None);
    };
    let posts = Post::query()
        .filter(readable(scope.viewer) & col("posts.author_id").is_in(vec![first, second]))
        .filter(col("posts.published_at").gt(now() - (WEEKS * 7 * 24).hours()))
        .get()
        .await?;
    let zone = prefs::zone(scope.viewer).await?;
    let weeks = (0..WEEKS)
        .map(|week| {
            let until = now() - (week * 7 * 24).hours();
            let from = now() - ((week + 1) * 7 * 24).hours();
            let of = |author: u64| {
                posts
                    .iter()
                    .filter(|post| post.author_id == author)
                    .filter(|post| post.published_at.is_some_and(|at| at > from && at <= until))
                    .count() as u64
            };

            Week {
                from: day(from, &zone),
                first: of(first),
                second: of(second),
            }
        })
        .collect();

    Ok(Some(Comparison {
        first: one,
        second: other,
        weeks,
    }))
}

/// A recent addition that was easy to make without meaning it.
#[derive(Debug, Serialize)]
pub struct Added {
    pub person: Option<PersonSummary>,
    pub topic: Option<String>,
    pub via: String,
}

pub async fn accidental(reader: u64) -> laravel::Result<Vec<Added>> {
    let (rows, topics) = manage::accidental(reader).await?;
    let mut found = Vec::new();
    for row in rows {
        if let Some(person) = visible(reader, &[row.followed_id]).await?.pop() {
            found.push(Added {
                person: Some(person),
                topic: None,
                via: row.via,
            });
        }
    }
    found.extend(topics.into_iter().map(|row| Added {
        person: None,
        topic: Some(row.key),
        via: row.via,
    }));

    Ok(found)
}
