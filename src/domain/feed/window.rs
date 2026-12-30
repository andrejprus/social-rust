//! One page of a feed. A page is found by `(published_at, id)` below the last one shown, never
//! past the moment the reader started reading: what appears meanwhile moves nothing.

use std::collections::{HashMap, HashSet};

use laravel::db::{Condition, col};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::scope::{Scope, of_topics};
use super::{Tab, merge, ranked, sets};
use crate::domain::day_start;
use crate::domain::follows::{self, State};
use crate::domain::friends::{self, PersonSummary};
use crate::domain::posts::view::{self, View};
use crate::domain::posts::{self, audience};
use crate::models::{EditKind, FeedRead, Post, PostFormat, PostRevision, PostTopic, UserInterest};

pub const PER_PAGE: usize = 20;
/// Posts shown to choose a source by, or as an example.
const PREVIEW: u64 = 5;
const SUGGESTED: usize = 5;
/// How far back an author has to have written to be suggested.
const RECENT_DAYS: i64 = 90;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// Where a page starts: the slice being read, the post it goes on from and in which
/// direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub slice: Timestamp,
    /// Nothing for the first page.
    pub after: Option<(Timestamp, u64)>,
    /// Towards the newer posts: the page above the one that starts here.
    pub newer: bool,
}

impl Cursor {
    pub fn start(slice: Timestamp) -> Self {
        Self {
            slice,
            after: None,
            newer: false,
        }
    }

    /// Everything from `post` down, itself first.
    pub fn from(slice: Timestamp, post: &Post) -> Self {
        Self {
            after: post.published_at.map(|at| (at, post.id.saturating_add(1))),
            ..Self::start(slice)
        }
    }

    /// Everything that came out before `end`.
    pub fn before(slice: Timestamp, end: Timestamp) -> Self {
        Self {
            after: Some((end, 0)),
            ..Self::start(slice)
        }
    }

    pub fn encode(&self) -> String {
        let (at, id) = self.after.unwrap_or((self.slice, u64::MAX));
        let direction = if self.newer { ".n" } else { "" };

        format!(
            "{}.{}.{id}{direction}",
            self.slice.as_microsecond(),
            at.as_microsecond()
        )
    }

    /// Anything that is not a cursor reads as none. The right to read is asked of every row
    /// whatever the cursor says, and no slice reaches past this moment: what may still be
    /// taken back is not out.
    pub fn decode(value: &str) -> Option<Self> {
        let mut parts = value.split('.');
        let slice = Timestamp::from_microsecond(parts.next()?.parse().ok()?).ok()?;
        let at = Timestamp::from_microsecond(parts.next()?.parse().ok()?).ok()?;
        let id = parts.next()?.parse().ok()?;
        let newer = match parts.next() {
            None => false,
            Some("n") => true,
            Some(_) => return None,
        };

        parts.next().is_none().then_some(Self {
            slice: slice.min(now()),
            after: Some((at, id)),
            newer,
        })
    }
}

/// The filters of a feed. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Filters {
    /// `author:<id>` or `topic:<key>`.
    pub source: String,
    pub format: String,
    /// `today`, `since_yesterday` or `week`, in the reader's zone.
    pub period: String,
    /// `unread`.
    pub read: String,
    pub language: String,
    pub zone: String,
    /// The reader's own set being read. It chooses the list and narrows nothing.
    pub set: String,
}

impl Filters {
    /// Whether posts are chosen by what they are; repeats are then not stacked, or asking
    /// for one author would lose what was stacked under another.
    pub fn narrows(&self) -> bool {
        [&self.source, &self.format, &self.period, &self.language]
            .iter()
            .any(|value| !value.is_empty())
    }

    pub fn active(&self) -> bool {
        [&self.source, &self.format, &self.period, &self.read, &self.language]
            .iter()
            .any(|value| !value.is_empty())
    }
}

fn nothing() -> Condition {
    laravel::db::any(std::iter::empty::<Condition>())
}

/// Published by `as_of` and, for everybody but the author, past the time it could still be
/// taken back.
fn out(viewer: u64, as_of: Timestamp) -> Condition {
    col("posts.stage").eq("published")
        & col("posts.published_at").le(as_of)
        & (col("posts.author_id").eq(viewer) | col("posts.announce_at").is_null() | col("posts.announce_at").le(as_of))
        & (col("posts.expires_at").is_null() | col("posts.expires_at").gt(now()))
}

/// What the reader may read of what is out.
pub(super) fn readable(viewer: u64, as_of: Timestamp) -> Condition {
    audience::readable_by(Some(viewer)) & out(viewer, as_of)
}

/// What `tab` holds for the reader after its filters, as of the moment the reading began.
pub(super) fn wanted(scope: &Scope, tab: Tab, filters: &Filters, slice: Timestamp) -> Condition {
    held(scope, tab, filters, slice) & narrowed(scope, tab, filters)
}

/// The topics of these posts.
pub(super) async fn marked_with(posts: &[u64]) -> laravel::Result<HashMap<u64, Vec<String>>> {
    let mut found: HashMap<u64, Vec<String>> = HashMap::new();
    for row in PostTopic::query()
        .filter(PostTopic::post_id.is_in(posts.to_vec()))
        .get()
        .await?
        .iter()
    {
        found.entry(row.post_id).or_default().push(row.topic.clone());
    }

    Ok(found)
}

/// Everything `tab` holds for the reader, repeats stacked as these filters leave them.
fn held(scope: &Scope, tab: Tab, filters: &Filters, as_of: Timestamp) -> Condition {
    readable(scope.viewer, as_of)
        & scope.drawn(tab, as_of)
        & scope.allowed(tab)
        & scope.unfolded(tab, filters.narrows())
}

/// The first moment of the period, in the reader's zone.
fn since(period: &str, zone: &str) -> Option<Timestamp> {
    let today = now()
        .in_tz(zone)
        .or_else(|_| now().in_tz("UTC"))
        .ok()?
        .date()
        .to_string();
    let back = match period {
        "today" => 0,
        "since_yesterday" => -1,
        "week" => -6,
        _ => return None,
    };

    day_start(&today, back, zone)
}

fn narrowed(scope: &Scope, tab: Tab, filters: &Filters) -> Condition {
    let mut wanted = col("posts.id").is_not_null();
    if !filters.source.is_empty() {
        wanted &= match filters.source.split_once(':') {
            Some(("author", id)) => id
                .parse::<u64>()
                .map_or_else(|_| nothing(), |id| col("posts.author_id").eq(id)),
            Some(("topic", key)) => of_topics(vec![key.to_owned()]),
            _ => nothing(),
        };
    }
    match filters.format.as_str() {
        "" => {}
        "link" => wanted &= col("posts.canonical_url").is_not_null(),
        format @ ("text" | "image" | "mixed" | "poll") => wanted &= col("posts.format").eq(format.to_owned()),
        _ => wanted &= nothing(),
    }
    if !filters.period.is_empty() {
        wanted &=
            since(&filters.period, &filters.zone).map_or_else(nothing, |start| col("posts.published_at").ge(start));
    }
    match filters.read.as_str() {
        "" => {}
        "unread" => wanted &= scope.marks.unread(tab),
        _ => wanted &= nothing(),
    }
    if !filters.language.is_empty() {
        wanted &= col("posts.language").eq(filters.language.clone());
    }

    wanted
}

/// The formats a feed can be narrowed to.
pub const FORMATS: [PostFormat; 4] = [PostFormat::Text, PostFormat::Image, PostFormat::Mixed, PostFormat::Poll];

/// How many posts these filters leave in `tab`, counted after everything that hides one.
pub async fn count(scope: &Scope, tab: Tab, filters: &Filters) -> laravel::Result<u64> {
    Post::query()
        .filter(held(scope, tab, filters, now()) & narrowed(scope, tab, filters))
        .count()
        .await
}

/// One card of the feed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub post: View,
    /// Not read yet.
    pub unread: bool,
    /// Was on the reader's screen before.
    pub seen: bool,
    /// Came out after the reader's previous visit.
    pub new_since_visit: bool,
    pub fave: bool,
    /// Not from anything the reader subscribed to: a friend's.
    pub outside: bool,
    /// Which of the reader's sources brought it.
    pub from: ranked::From,
    /// The subscribed topic that brought it, where a topic did.
    pub topic: Option<String>,
    /// Its author said a correction changed much.
    pub corrected: bool,
    /// The repeats folded under it.
    pub stack: Option<merge::Stacked>,
}

#[derive(Debug)]
pub struct Page {
    pub items: Vec<Item>,
    pub next: Option<Cursor>,
    /// The page above, where the reading did not start at the top.
    pub previous: Option<Cursor>,
    /// Posts of the slice below this page.
    pub remaining: Option<u64>,
    /// Posts of the slice above it.
    pub above: Option<u64>,
    /// When the oldest post of the slice came out.
    pub oldest: Option<Timestamp>,
}

/// How the reader wants a page arranged.
#[derive(Clone, Copy, Debug, Default)]
pub struct Arrangement {
    /// When the reader was here before.
    pub previous_visit: Option<Timestamp>,
}

/// When others were told of a post.
fn announced(post: &Post) -> Option<Timestamp> {
    post.announce_at.or(post.published_at)
}

async fn marks_of(viewer: u64, posts: &[Post]) -> laravel::Result<HashMap<u64, FeedRead>> {
    Ok(FeedRead::query()
        .filter(FeedRead::user_id.eq(viewer))
        .filter(FeedRead::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|row| (row.post_id, row.clone()))
        .collect())
}

/// The posts as cards of `tab`.
pub(super) async fn items(
    scope: &Scope,
    tab: Tab,
    found: Vec<Post>,
    arrangement: Arrangement,
    filters: &Filters,
) -> laravel::Result<Vec<Item>> {
    let marks = marks_of(scope.viewer, &found).await?;
    let faves = scope.faves();
    let ids: Vec<u64> = found.iter().map(|post| post.id).collect();
    let topics = marked_with(&ids).await?;
    let corrected: HashSet<u64> = PostRevision::query()
        .filter(PostRevision::post_id.is_in(ids))
        .filter(col("post_revisions.edit_kind").eq(EditKind::Major.as_str()))
        .get()
        .await?
        .iter()
        .map(|revision| revision.post_id)
        .collect();
    let mut items = Vec::new();
    for post in found {
        let Some(view) = view::view(&post, Some(scope.viewer), None).await? else {
            continue;
        };
        let own = post.author_id == scope.viewer;
        let mark = marks.get(&post.id);
        let marked = topics.get(&post.id).map_or(&[][..], Vec::as_slice);
        let from = ranked::source_of(scope, tab, &post, marked);
        let stack = match scope.stack(tab, post.id).filter(|_| !filters.narrows()) {
            Some(stack) => merge::told(scope, stack).await?,
            None => None,
        };
        items.push(Item {
            stack,
            id: post.public_id.clone(),
            post: view,
            unread: scope.marks.is_unread(tab, &post, mark),
            seen: own || mark.is_some(),
            new_since_visit: !own
                && arrangement
                    .previous_visit
                    .is_some_and(|visit| announced(&post).is_some_and(|at| at > visit)),
            fave: faves.contains_key(&post.author_id),
            outside: from == ranked::From::Friend,
            from,
            topic: (from == ranked::From::Topic)
                .then(|| marked.iter().find(|topic| scope.topics.contains(topic)).cloned())
                .flatten(),
            corrected: corrected.contains(&post.id),
        });
    }

    Ok(items)
}

/// Posts further on from `(at, id)` in the given direction.
pub(super) fn beyond(at: Timestamp, id: u64, newer: bool) -> Condition {
    let (time, row) = (col("posts.published_at"), col("posts.id"));
    if newer {
        time.gt(at) | (col("posts.published_at").eq(at) & row.gt(id))
    } else {
        time.lt(at) | (col("posts.published_at").eq(at) & row.lt(id))
    }
}

pub(super) async fn counted(wanted: Condition) -> laravel::Result<u64> {
    Post::query().filter(wanted).count().await
}

pub async fn page(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    cursor: Cursor,
    arrangement: Arrangement,
) -> laravel::Result<Page> {
    let slice = || held(scope, tab, filters, cursor.slice) & narrowed(scope, tab, filters);
    let newer = cursor.newer;
    let mut from = cursor.after;
    let mut found: Vec<Post> = Vec::new();
    let mut items_found: Vec<Item> = Vec::new();
    let mut more = false;
    // A post that turns out not to be shown is made up for by the next one.
    'pages: loop {
        let mut wanted = slice();
        if let Some((at, id)) = from {
            wanted &= beyond(at, id, newer);
        }
        let query = Post::query().filter(wanted);
        let query = match newer {
            true => query.order_by(Post::published_at).order_by(Post::id),
            false => query.order_by(Post::published_at.desc()).order_by(Post::id.desc()),
        };
        let batch: Vec<Post> = query.limit(PER_PAGE as u64 + 1).get().await?.into_iter().collect();
        let last = batch.len() <= PER_PAGE;
        let cards = items(scope, tab, batch.clone(), arrangement, filters).await?;
        let mut cards: HashMap<String, Item> = cards.into_iter().map(|item| (item.id.clone(), item)).collect();
        for post in batch {
            from = post.published_at.map(|at| (at, post.id));
            let Some(item) = cards.remove(&post.public_id) else {
                continue;
            };
            if found.len() == PER_PAGE {
                more = true;
                break 'pages;
            }
            found.push(post);
            items_found.push(item);
        }
        if last {
            break;
        }
    }
    // Both directions are shown newest first.
    if newer {
        found.reverse();
        items_found.reverse();
    }
    let at = |post: Option<&Post>| post.and_then(|post| post.published_at.map(|at| (at, post.id)));
    let (first, last) = (at(found.first()), at(found.last()));
    let turn = |after: (Timestamp, u64), newer: bool| Cursor {
        slice: cursor.slice,
        after: Some(after),
        newer,
    };

    let above = match (newer, cursor.after.is_some(), first) {
        (false, false, _) => Some(0),
        (_, _, Some((time, id))) => Some(counted(slice() & beyond(time, id, true)).await?),
        _ => None,
    };
    let remaining = match (newer, last) {
        (false, Some((time, id))) if more => Some(counted(slice() & beyond(time, id, false)).await?),
        (false, _) => Some(0),
        _ => None,
    };
    let previous = first
        .filter(|_| above.is_some_and(|count| count > 0))
        .map(|first| turn(first, true));
    let next = last.filter(|_| !newer && more).map(|last| turn(last, false));
    let oldest = match newer {
        true => None,
        false => Post::query()
            .filter(slice())
            .order_by(Post::published_at)
            .first()
            .await?
            .and_then(|post| post.published_at),
    };

    Ok(Page {
        items: items_found,
        next,
        previous,
        remaining,
        above,
        oldest,
    })
}

/// The posts out between `since` and `until` that the page does not show yet: how many, and
/// the newest of them.
pub(super) async fn fresh(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    since: Timestamp,
    until: Timestamp,
    shown: &[String],
) -> laravel::Result<(u64, Vec<Post>)> {
    let announced_in = (col("posts.announce_at").gt(since)
        | (col("posts.announce_at").is_null() & col("posts.published_at").gt(since)))
        & col("posts.author_id").ne(scope.viewer);
    let wanted = || {
        held(scope, tab, filters, until)
            & narrowed(scope, tab, filters)
            & announced_in.clone()
            & !col("posts.public_id").is_in(shown.to_vec())
    };
    let count = counted(wanted()).await?;
    let newest = Post::query()
        .filter(wanted())
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(PER_PAGE as u64)
        .get()
        .await?
        .into_iter()
        .collect();

    Ok((count, newest))
}

/// The day with posts nearest to the one asked for, itself included, in the reader's zone.
/// `None` for text that is no date, or where the feed holds nothing at all.
pub async fn nearest_day(
    scope: &Scope,
    tab: Tab,
    filters: &Filters,
    date: &str,
    zone: &str,
) -> laravel::Result<Option<String>> {
    let (Some(start), Some(end)) = (day_start(date, 0, zone), day_start(date, 1, zone)) else {
        return Ok(None);
    };
    // Only a day of the slice being read: what came out since is not on the page.
    let slice = || held(scope, tab, filters, scope.as_of) & narrowed(scope, tab, filters);
    let older = Post::query()
        .filter(slice() & col("posts.published_at").lt(end))
        .order_by(Post::published_at.desc())
        .first()
        .await?
        .and_then(|post| post.published_at);
    let newer = match older {
        Some(at) if at >= start => None,
        _ => Post::query()
            .filter(slice() & col("posts.published_at").ge(end))
            .order_by(Post::published_at)
            .first()
            .await?
            .and_then(|post| post.published_at),
    };
    // The earlier day where both are as far.
    let found = match (older, newer) {
        (Some(before), Some(after)) => {
            let back = start.as_second() - before.as_second();
            let ahead = after.as_second() - end.as_second();
            Some(if ahead < back { after } else { before })
        }
        (before, after) => before.or(after),
    };

    Ok(found.and_then(|at| {
        let zoned = at.in_tz(zone).or_else(|_| at.in_tz("UTC")).ok()?;

        Some(zoned.date().to_string())
    }))
}

/// Why a feed shows nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Empty {
    Filtered,
    /// Nothing to draw from yet.
    NoSources,
    /// There are posts, and the reader's own mutes keep them out.
    Muted,
    /// There are posts, and the reader's own rules keep them out.
    Rules,
    /// Sources there are; they wrote nothing the reader may read.
    Quiet,
    /// A set: none of its posts meets its conditions.
    Criteria,
    /// A set: what meets them is older than it reaches back.
    Window,
    /// A set: its sources are not there for the reader any more.
    Unavailable,
}

/// `slice` is the moment the list was read at: an older slice may be empty where the feed is
/// not, and nothing hides that.
pub async fn why_empty(scope: &Scope, tab: Tab, filters: &Filters, slice: Timestamp) -> laravel::Result<Empty> {
    if filters.active() {
        return Ok(Empty::Filtered);
    }
    if tab == Tab::Set {
        return sets::why_empty(scope, slice).await;
    }
    if !scope.has_sources(tab).await? {
        return Ok(Empty::NoSources);
    }
    let held = || readable(scope.viewer, slice) & scope.sources(tab);
    if !Post::query().filter(held()).exists().await? {
        return Ok(Empty::Quiet);
    }
    let unmuted = Post::query().filter(held() & scope.unmuted(tab)).exists().await?;

    Ok(if unmuted { Empty::Rules } else { Empty::Muted })
}

/// What of the reader's choice their rules keep out of `tab`; nothing where none does. What
/// they muted anyway is not counted.
pub fn skipped_from(scope: &Scope, tab: Tab) -> Option<Condition> {
    let verdicts = scope.verdicts.as_ref()?;

    Some(
        readable(scope.viewer, now())
            & scope.drawn(tab, now())
            & scope.unmuted(tab)
            & col("posts.id").is_in(verdicts.hidden(tab)),
    )
}

/// How many posts of the reader's choice their rules keep out, and the newest of them.
pub async fn skipped(scope: &Scope, tab: Tab, filters: &Filters) -> laravel::Result<(u64, Option<String>)> {
    let Some(held) = skipped_from(scope, tab) else {
        return Ok((0, None));
    };
    let wanted = || held.clone() & narrowed(scope, tab, filters);
    let count = counted(wanted()).await?;
    let newest = Post::query()
        .filter(wanted())
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .first()
        .await?
        .map(|post| post.public_id.clone());

    Ok((count, newest))
}

/// Whether `tab` holds something unseen that came out after `visit`.
pub async fn has_new(scope: &Scope, tab: Tab, visit: Timestamp) -> laravel::Result<bool> {
    let later =
        col("posts.announce_at").gt(visit) | (col("posts.announce_at").is_null() & col("posts.published_at").gt(visit));

    Post::query()
        .filter(held(scope, tab, &Filters::default(), now()) & later & scope.marks.unread(tab))
        .exists()
        .await
}

async fn views(viewer: u64, wanted: Condition, limit: u64) -> laravel::Result<Vec<View>> {
    let found = Post::query()
        .filter(wanted)
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(limit)
        .get()
        .await?;
    let mut shown = Vec::new();
    for post in found.into_iter() {
        if let Some(view) = view::view(&post, Some(viewer), None).await? {
            shown.push(view);
        }
    }

    Ok(shown)
}

/// The newest posts of a source one might follow, as far as they are open to the reader.
pub async fn preview(viewer: u64, kind: &str, key: &str) -> laravel::Result<Vec<View>> {
    let source = match (kind, key.parse::<u64>()) {
        ("author", Ok(author)) => col("posts.author_id").eq(author),
        ("topic", _) => of_topics(vec![key.to_owned()]),
        _ => return Ok(Vec::new()),
    };

    views(viewer, readable(viewer, now()) & source, PREVIEW).await
}

fn open_to_members() -> Condition {
    col("posts.audience").is_in(vec!["everyone", "members"])
}

/// What a feed looks like, for a reader who has no source yet: a few public posts.
pub async fn sample(viewer: u64) -> laravel::Result<Vec<View>> {
    let public = col("posts.audience").eq("everyone") & col("posts.author_id").ne(viewer);
    let scope = Scope::of(viewer).await?;

    views(viewer, readable(viewer, now()) & public & scope.allowed(Tab::All), 3).await
}

/// A post the rules keep out of the common feed. Its words are not sent: they are what the
/// reader chose not to see.
#[derive(Serialize)]
pub struct Skipped {
    pub id: String,
    pub author: PersonSummary,
    pub rule: u64,
}

/// How many posts the reader's rules skip, and the newest `limit` of them with the rule that
/// keeps each out.
pub async fn skipped_newest(scope: &Scope, limit: u64) -> laravel::Result<(u64, Vec<Skipped>)> {
    let (count, _) = skipped(scope, Tab::All, &Filters::default()).await?;
    let (Some(held), Some(verdicts)) = (skipped_from(scope, Tab::All), &scope.verdicts) else {
        return Ok((0, Vec::new()));
    };
    let posts = Post::query()
        .filter(held)
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(limit)
        .get()
        .await?;
    let rules = verdicts
        .reasons(Tab::All, &posts.iter().map(|post| post.id).collect::<Vec<_>>())
        .await?;
    let mut found = Vec::new();
    for post in posts.iter() {
        if let Some(rule) = rules.get(&post.id).copied()
            && let Some(author) = friends::summary(scope.viewer, post.author_id).await?
        {
            found.push(Skipped {
                id: post.public_id.clone(),
                author,
                rule,
            });
        }
    }

    Ok((count, found))
}

/// The post a link from elsewhere pointed at, if the reader may read it now.
pub async fn linked(viewer: u64, public_id: &str) -> laravel::Result<Option<View>> {
    let Some(post) = posts::find(public_id).await? else {
        return Ok(None);
    };
    let unannounced = post.author_id != viewer && post.announce_at.is_some_and(|at| at > now());
    if post.stage != crate::models::PostStage::Published
        || unannounced
        || !audience::can_read(&post, Some(viewer)).await?
    {
        return Ok(None);
    }

    view::view(&post, Some(viewer), None).await
}

/// An author worth a first follow.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub person: PersonSummary,
    /// What of the reader's interests they write about.
    pub topics: Vec<String>,
}

/// Authors with public posts the reader may follow, those writing about the reader's
/// interests first. Blocked, quieted and muted people are never among them.
pub async fn suggestions(viewer: u64) -> laravel::Result<Vec<Suggestion>> {
    let scope = Scope::of(viewer).await?;
    let recent = col("posts.published_at").gt(now() - (RECENT_DAYS * 24).hours());
    let wanted = readable(viewer, now())
        & open_to_members()
        & recent
        & col("posts.author_id").ne(viewer)
        & !friends::ids_condition("posts.author_id", viewer)
        & scope.allowed(Tab::All);
    let found = Post::query()
        .filter(wanted)
        .order_by(Post::published_at.desc())
        .limit(200)
        .get()
        .await?;
    let interests: Vec<String> = UserInterest::query()
        .filter(UserInterest::user_id.eq(viewer))
        .get()
        .await?
        .iter()
        .map(|row| row.interest.clone())
        .collect();
    let marks = PostTopic::query()
        .filter(PostTopic::post_id.is_in(found.iter().map(|post| post.id).collect::<Vec<_>>()))
        .get()
        .await?;
    // Newest first, each author once, with the shared interests of all their posts.
    let mut order = Vec::new();
    let mut shared: HashMap<u64, Vec<String>> = HashMap::new();
    for post in found.iter() {
        if !shared.contains_key(&post.author_id) {
            order.push(post.author_id);
        }
        let topics = shared.entry(post.author_id).or_default();
        for mark in marks.iter().filter(|mark| mark.post_id == post.id) {
            if interests.contains(&mark.topic) && !topics.contains(&mark.topic) {
                topics.push(mark.topic.clone());
            }
        }
    }
    order.sort_by_key(|author| std::cmp::Reverse(shared.get(author).map_or(0, Vec::len)));
    let mut offered = Vec::new();
    for author in order {
        if offered.len() == SUGGESTED {
            break;
        }
        if follows::state(viewer, author).await? != State::None {
            continue;
        }
        let Some(person) = friends::summary(viewer, author).await? else {
            continue;
        };
        offered.push(Suggestion {
            person,
            topics: shared.remove(&author).unwrap_or_default(),
        });
    }

    Ok(offered)
}
