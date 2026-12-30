//! The feed in an order that is not by time alone. A stretch of the newest posts is taken,
//! everything hidden left out before, put in order and kept, so that pages are cut from one
//! list and positions stay while the reader reads. Older stretches follow the same way.

use std::collections::HashMap;

use laravel::db::col;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::rank::{self, Candidate, Placed, Setup};
use super::scope::Scope;
use super::window::{self, Arrangement, Filters, Item, PER_PAGE};
use super::{Tab, prefs, rules};
use crate::domain::comments::counts;
use crate::domain::friends;
use crate::models::{FeedRead, FeedWindow, Post, PostTopic, User};

/// The posts ordered together.
pub const CHUNK: usize = 100;
/// How long a list is kept after it was last read.
const KEPT_HOURS: i64 = 24;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// Which list an order was made for: another feed, filter, priority or starting point (a chosen
/// day or post) is another list.
pub fn list_key(tab: Tab, filters: &Filters, setup: &Setup, from: Option<(Timestamp, u64)>, stamp: &str) -> String {
    let from = from
        .map(|(at, id)| format!("{}.{id}", at.as_second()))
        .unwrap_or_default();
    let filters = [
        &filters.source,
        &filters.format,
        &filters.period,
        &filters.read,
        &filters.language,
    ]
    .map(String::as_str)
    .join("|");

    format!(
        "{}|{from}|{filters}|{}|{stamp}",
        tab.as_str(),
        serde_json::to_string(setup).unwrap_or_default()
    )
}

/// Whether the list was made under the rules, mutes and sources the reader has now. One made
/// under others leaves out what is wanted since.
pub fn current(window: &FeedWindow, stamp: &str) -> bool {
    window.list_key.rsplit('|').next() == Some(stamp)
}

/// `w.<token>.<first place>`, with the place to stop before for the pages above.
pub fn cursor(token: &str, from: usize, to: Option<usize>) -> String {
    match to {
        Some(to) => format!("w.{token}.{from}.{to}"),
        None => format!("w.{token}.{from}"),
    }
}

/// Anything that is not such a cursor reads as none.
pub fn decode(value: &str) -> Option<(String, usize, Option<usize>)> {
    let mut parts = value.split('.');
    if parts.next()? != "w" {
        return None;
    }
    let token = parts.next()?.to_owned();
    let from = parts.next()?.parse().ok()?;
    let to = match parts.next() {
        Some(to) => Some(to.parse().ok()?),
        None => None,
    };

    parts.next().is_none().then_some((token, from, to))
}

/// The reader's own list with this token; another's is the same as none.
pub async fn find(reader: u64, token: &str) -> laravel::Result<Option<FeedWindow>> {
    FeedWindow::query()
        .filter(FeedWindow::user_id.eq(reader))
        .filter(col("feed_windows.token").eq(token.to_owned()))
        .filter(col("feed_windows.expires_at").gt(now()))
        .first()
        .await
}

/// The list this reader was last given for the same feed, filters and priorities.
pub async fn latest(reader: u64, key: &str) -> laravel::Result<Option<FeedWindow>> {
    FeedWindow::query()
        .filter(FeedWindow::user_id.eq(reader))
        .filter(col("feed_windows.list_key").eq(key.to_owned()))
        .filter(col("feed_windows.expires_at").gt(now()))
        .order_by(FeedWindow::id.desc())
        .first()
        .await
}

pub fn entries(window: &FeedWindow) -> Vec<Placed> {
    serde_json::from_str(&window.entries).unwrap_or_default()
}

/// Where a post stands in the list, from 0.
pub fn place_of(window: &FeedWindow, post: u64) -> Option<usize> {
    entries(window).iter().position(|entry| entry.id == post)
}

/// The next stretch of candidates below `from`, and where the one after it starts.
async fn stretch(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    slice: Timestamp,
    from: Option<(Timestamp, u64)>,
) -> laravel::Result<(Vec<Post>, Option<(Timestamp, u64)>)> {
    let mut wanted = window::wanted(scope, tab, filters, slice);
    if let Some((at, id)) = from {
        wanted &= window::beyond(at, id, false);
    }
    let mut posts: Vec<Post> = Post::query()
        .filter(wanted)
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(CHUNK as u64 + 1)
        .get()
        .await?
        .into_iter()
        .collect();
    let more = posts.len() > CHUNK;
    posts.truncate(CHUNK);
    let rest = posts
        .last()
        .filter(|_| more)
        .and_then(|post| post.published_at.map(|at| (at, post.id)));

    Ok((posts, rest))
}

/// What the order needs to know of each post.
pub async fn describe(
    scope: &Scope,
    posts: &[Post],
    replies: rank::Replies,
    slice: Timestamp,
) -> laravel::Result<Vec<Candidate>> {
    let signals = match replies {
        rank::Replies::Off => HashMap::new(),
        _ => {
            let friends: Vec<u64> = User::query()
                .filter(friends::ids_condition("users.id", scope.viewer))
                .get()
                .await?
                .iter()
                .map(|user| user.id)
                .collect();
            counts::signals(scope.viewer, posts, &friends, slice).await?
        }
    };
    let ids: Vec<u64> = posts.iter().map(|post| post.id).collect();
    let mut topics: HashMap<u64, Vec<String>> = HashMap::new();
    for row in PostTopic::query()
        .filter(PostTopic::post_id.is_in(ids))
        .get()
        .await?
        .iter()
    {
        topics.entry(row.post_id).or_default().push(row.topic.clone());
    }
    let faves = scope.faves();
    let young = now() - (rank::NEW_DAYS * 24).hours();
    let new: Vec<u64> = scope
        .follows
        .iter()
        .filter(|row| row.started_at.is_some_and(|at| at > young))
        .map(|row| row.followed_id)
        .collect();
    let own = rules::host(&laravel::config().app.url);
    let subjects = rules::subjects(scope.viewer, posts).await?;
    let seen: Vec<u64> = FeedRead::query()
        .filter(FeedRead::user_id.eq(scope.viewer))
        .filter(FeedRead::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .filter(col("feed_reads.forced_unread").eq(false))
        .get()
        .await?
        .iter()
        .map(|mark| mark.post_id)
        .collect();

    Ok(posts
        .iter()
        .zip(subjects)
        .map(|(post, subject)| Candidate {
            id: post.id,
            author: post.author_id,
            at: post.published_at.map_or(0, |at| at.as_second()),
            long: post.plain_text.chars().count() > rank::LONG_TEXT,
            external: subject.hosts.iter().any(|host| Some(host) != own.as_ref()),
            fave_rank: faves.get(&post.author_id).copied().unwrap_or(0),
            new_author: new.contains(&post.author_id),
            seen: seen.contains(&post.id),
            topics: topics.remove(&post.id).unwrap_or_default(),
            friend_reply: signals
                .get(&post.id)
                .and_then(|found| found.friend_reply)
                .map(|at| at.as_second()),
            recent_replies: signals.get(&post.id).map_or(0, |found| found.recent),
        })
        .collect())
}

/// Orders the newest stretch below `from` and keeps it for the reader.
pub async fn open(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    slice: Timestamp,
    from: Option<(Timestamp, u64)>,
    setup: Setup,
) -> laravel::Result<FeedWindow> {
    let (posts, rest) = stretch(scope, tab, filters, slice, from).await?;
    let candidates = describe(scope, &posts, setup.replies, slice).await?;
    let placed = rank::arrange(&candidates, setup, slice.as_second(), PER_PAGE);
    FeedWindow::query()
        .filter(FeedWindow::user_id.eq(scope.viewer))
        .filter(col("feed_windows.expires_at").le(now()))
        .delete()
        .await?;

    create!(FeedWindow {
        user_id: scope.viewer,
        token: laravel::str::random(32),
        list_key: list_key(tab, filters, &setup, from, &scope.stamp()),
        entries: serde_json::to_string(&placed)?,
        rest_at: rest.map(|(at, _)| at),
        rest_id: rest.map(|(_, id)| id as i64),
        slice_at: slice,
        expires_at: now() + KEPT_HOURS.hours(),
    })
    .await
}

/// The authors of the last `count` places of a list, in its order.
async fn last_authors(held: &[Placed], count: i64) -> laravel::Result<Vec<u64>> {
    let count = usize::try_from(count).unwrap_or(0);
    let ids: Vec<u64> = held[held.len().saturating_sub(count)..]
        .iter()
        .map(|entry| entry.id)
        .collect();
    let authors: HashMap<u64, u64> = Post::query()
        .filter(Post::id.is_in(ids.clone()))
        .get()
        .await?
        .iter()
        .map(|post| (post.id, post.author_id))
        .collect();

    Ok(ids.iter().filter_map(|id| authors.get(id).copied()).collect())
}

/// Adds the next older stretch, ordered among itself.
async fn extend(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    window: &mut FeedWindow,
    setup: Setup,
) -> laravel::Result<()> {
    let from = window
        .rest_at
        .zip(window.rest_id)
        .map(|(at, id)| (at, u64::try_from(id).unwrap_or(0)));
    let (posts, rest) = stretch(scope, tab, filters, window.slice_at, from).await?;
    let candidates = describe(scope, &posts, setup.replies, window.slice_at).await?;
    let mut held = entries(window);
    let before = held.len();
    let tail = last_authors(&held, setup.ranking.author_gap).await?;
    held.extend(
        rank::arrange_after(&candidates, setup, window.slice_at.as_second(), PER_PAGE, &tail)
            .into_iter()
            .map(|mut entry| {
                entry.chrono += before;
                entry
            }),
    );
    let held = serde_json::to_string(&held)?;
    update!(window {
        entries: held,
        rest_at: rest.map(|(at, _)| at),
        rest_id: rest.map(|(_, id)| id as i64),
    })
    .await?;

    Ok(())
}

#[derive(Debug)]
pub struct Page {
    pub items: Vec<Item>,
    pub next: Option<String>,
    pub previous: Option<String>,
    pub remaining: Option<u64>,
    pub above: Option<u64>,
    pub oldest: Option<Timestamp>,
}

/// The posts from place `from` of the kept list, stopping before `to` where a page above is
/// asked for. Each is checked again as it is read, and a hidden one is made up for.
pub async fn page(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    mut window: FeedWindow,
    (from, to): (usize, Option<usize>),
    setup: Setup,
    arrangement: Arrangement,
) -> laravel::Result<Page> {
    let slice = window.slice_at;
    let mut held = entries(&window);
    let from = from.min(held.len());
    let mut at = from;
    let mut found: Vec<Post> = Vec::new();
    while found.len() < PER_PAGE {
        let end = to.map_or(held.len(), |to| to.min(held.len()));
        if at >= end {
            if to.is_some() || window.rest_id.is_none() {
                break;
            }
            extend(scope, tab, filters, &mut window, setup).await?;
            held = entries(&window);
            continue;
        }
        let next = end.min(at + PER_PAGE - found.len());
        let ids: Vec<u64> = held[at..next].iter().map(|entry| entry.id).collect();
        let mut posts: HashMap<u64, Post> = Post::query()
            .filter(window::wanted(scope, tab, filters, slice) & col("posts.id").is_in(ids.clone()))
            .get()
            .await?
            .into_iter()
            .map(|post| (post.id, post.clone()))
            .collect();
        found.extend(ids.iter().filter_map(|id| posts.remove(id)));
        at = next;
    }
    let items = window::items(scope, tab, found, arrangement, filters).await?;

    let below: Vec<u64> = held[at.min(held.len())..].iter().map(|entry| entry.id).collect();
    let remaining = match to {
        Some(_) => None,
        None => {
            let kept =
                window::counted(window::wanted(scope, tab, filters, slice) & col("posts.id").is_in(below)).await?;
            let rest = match window.rest_at.zip(window.rest_id) {
                Some((time, id)) => {
                    let id = u64::try_from(id).unwrap_or(0);
                    window::counted(window::wanted(scope, tab, filters, slice) & window::beyond(time, id, false))
                        .await?
                }
                None => 0,
            };

            Some(kept + rest)
        }
    };
    let next = (to.is_none() && remaining.is_some_and(|left| left > 0)).then(|| cursor(&window.token, at, None));
    let previous = (from > 0).then(|| cursor(&window.token, from.saturating_sub(PER_PAGE), Some(from)));
    let oldest = Post::query()
        .filter(window::wanted(scope, tab, filters, slice))
        .order_by(Post::published_at)
        .first()
        .await?
        .and_then(|post| post.published_at);
    // Read again, the list stays as long as it is in use.
    update!(window {
        expires_at: now() + KEPT_HOURS.hours()
    })
    .await?;

    Ok(Page {
        items,
        next,
        previous,
        remaining,
        above: Some(from as u64),
        oldest,
    })
}

/// Where a post comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum From {
    Own,
    Followed,
    Topic,
    /// Not subscribed to: there because of the friendship.
    Friend,
    /// Neither: there because a set of the reader's own draws from it.
    Set,
}

#[derive(Debug, Serialize)]
pub struct Weight {
    pub name: String,
    /// Hours it moves a post it applies to, up or down.
    pub hours: i64,
    pub applied: bool,
}

/// Why a post stands where it does.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Explanation {
    /// `newest`, `faves` or `weighted`.
    pub order: String,
    /// Places are counted from 1.
    pub position: u64,
    pub by_time: u64,
    pub source: From,
    pub favourite: bool,
    pub weights: Vec<Weight>,
    pub ageing: i64,
    pub moved: Vec<String>,
    /// What raised it above its time: `friend_reply` or `discussion`. Never who.
    pub bumped_by: Option<String>,
    pub edited_at: Option<Timestamp>,
}

/// The reason for one post's place, or `None` where the reader's feed does not hold it.
/// `window` is the kept list they look at, for the orders that have one.
pub async fn explain(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    public_id: &str,
    order: &str,
    setup: Setup,
    window: Option<&FeedWindow>,
) -> laravel::Result<Option<Explanation>> {
    let slice = window.map_or(scope.as_of, |window| window.slice_at);
    let Some(post) = Post::query()
        .filter(window::wanted(scope, tab, filters, slice) & col("posts.public_id").eq(public_id.to_owned()))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let Some(at) = post.published_at else {
        return Ok(None);
    };
    let newer =
        window::counted(window::wanted(scope, tab, filters, slice) & window::beyond(at, post.id, true)).await? + 1;
    let ranked = order != "newest";
    let entry = window.filter(|_| ranked).and_then(|window| {
        entries(window)
            .into_iter()
            .enumerate()
            .find(|(_, entry)| entry.id == post.id)
    });
    // A list that starts at a chosen day or post counts its places from there, by time too.
    let by_time = entry.as_ref().map_or(newer, |(_, entry)| entry.chrono as u64 + 1);
    let ranking = if ranked { setup.ranking } else { Default::default() };
    let weights = ranking
        .hours()
        .into_iter()
        .map(|(name, hours)| Weight {
            name: name.to_owned(),
            hours,
            applied: entry
                .as_ref()
                .is_some_and(|(_, entry)| entry.factors.iter().any(|(factor, _)| factor == name)),
        })
        .collect();
    let topics = window::marked_with(&[post.id]).await?;

    Ok(Some(Explanation {
        order: order.to_owned(),
        position: entry.as_ref().map_or(by_time, |(place, _)| *place as u64 + 1),
        by_time,
        source: source_of(scope, tab, &post, topics.get(&post.id).map_or(&[][..], Vec::as_slice)),
        favourite: scope.faves().contains_key(&post.author_id),
        weights,
        ageing: ranking.ageing(),
        bumped_by: entry.as_ref().and_then(|(_, entry)| {
            entry
                .factors
                .iter()
                .find(|(name, _)| name == "friend_reply" || name == "discussion")
                .map(|(name, _)| name.clone())
        }),
        moved: entry.map(|(_, entry)| entry.moved).unwrap_or_default(),
        edited_at: post.edited_at,
    }))
}

pub(super) fn source_of(scope: &Scope, tab: Tab, post: &Post, topics: &[String]) -> From {
    if post.author_id == scope.viewer {
        From::Own
    } else if scope.followed().contains(&post.author_id) {
        From::Followed
    } else if matches!(post.audience.as_str(), "everyone" | "members")
        && topics.iter().any(|topic| scope.topics.contains(topic))
    {
        From::Topic
    } else if tab == Tab::Set {
        From::Set
    } else {
        From::Friend
    }
}

/// One post of a trial of priorities, beside where time alone puts it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub id: String,
    pub author: String,
    pub excerpt: String,
    pub by_time: usize,
}

/// The first places of `user`'s feed under `ranking`, saved or not.
pub async fn trial(user: u64, ranking: rank::Ranking, count: usize) -> laravel::Result<Vec<Sample>> {
    let settings = prefs::settings(user).await?;
    let setup = Setup {
        ranking,
        replies: rank::Replies::of(&settings.order_by),
        faves_first: settings.order_by == "faves",
        share: settings.fave_share,
    };

    samples(&Scope::of(user).await?, setup, count).await
}

/// The first places the newest posts would take under these priorities. Nothing is kept.
async fn samples(scope: &Scope, setup: Setup, count: usize) -> laravel::Result<Vec<Sample>> {
    let slice = now();
    let (posts, _) = stretch(scope, Tab::All, &Filters::default(), slice, None).await?;
    let candidates = describe(scope, &posts, setup.replies, slice).await?;
    let mut found = Vec::new();
    for entry in rank::arrange(&candidates, setup, slice.as_second(), PER_PAGE) {
        if found.len() == count {
            break;
        }
        let Some(post) = posts.iter().find(|post| post.id == entry.id) else {
            continue;
        };
        let Some(author) = crate::domain::friends::summary(scope.viewer, post.author_id).await? else {
            continue;
        };
        found.push(Sample {
            id: post.public_id.clone(),
            author: author.name,
            excerpt: crate::domain::posts::list::excerpt(
                &crate::domain::posts::mentions::words(post, scope.viewer).await?,
            ),
            by_time: entry.chrono + 1,
        });
    }

    Ok(found)
}
