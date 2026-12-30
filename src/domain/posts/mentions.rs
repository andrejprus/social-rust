//! People mentioned in a post. A mention in the text carries who is meant; the one row of that
//! person for the post decides whether a reader gets a link. Without a row, or with one that
//! does not allow it, the name is only words.

use std::collections::{BTreeMap, HashMap};

use laravel::db::{self, Condition, col};
use laravel::lang;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::content::{self, Block, Mark, MarkKind, Seen};
use super::{audience, list::excerpt, revisions};
use crate::domain::friends::{self, PersonSummary};
use crate::domain::notifications::{self, About, Event, Kind};
use crate::domain::privacy::policy::{self, TagStatus};
use crate::domain::privacy::profile::{may_see_card, may_see_card_as_told};
use crate::domain::scroll::Scrolled;
use crate::domain::{accounts, blocking, follows, profiles};
use crate::events::MentionSignalled;
use crate::models::{AVATAR_PATH, Audience, MentionStatus, Post, PostMention, User};

/// The most people one post mentions; further names stay words.
pub const MAX_MENTIONS: usize = 50;
/// One person is told about one post at most once in this time.
pub const NOTICE_GAP_HOURS: i64 = 24;
/// Names offered while writing.
const SUGGESTED: usize = 8;
const PER_PAGE: u64 = 20;
pub const MAX_QUERY: usize = 30;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// The words a mark covers; its ends count UTF-16 units.
fn covered(text: &str, mark: &Mark) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();

    units
        .get(mark.from..mark.to)
        .map(String::from_utf16_lossy)
        .unwrap_or_default()
}

/// Who the blocks mention, each person once, with every way the text writes their name.
pub fn named(blocks: &[Block]) -> BTreeMap<u64, Vec<String>> {
    let mut found: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for (text, marks) in content::marked(blocks) {
        for mark in marks.iter().filter(|mark| mark.kind == MarkKind::Mention) {
            if let Some(user) = mark.user {
                found.entry(user).or_default().push(covered(text, mark));
            }
        }
    }

    found
}

/// Whether `author` may link `target` right now: an account that can be seen, no block
/// between the two, a card the author may see and a mention policy that lets the author.
/// Which of these refused is never told.
pub async fn allowed(author: u64, target: &User) -> laravel::Result<bool> {
    if target.id == author {
        return Ok(true);
    }
    if !accounts::is_visible(target) || blocking::between(author, target.id).await? {
        return Ok(false);
    }
    let shown = User::query()
        .filter(User::id.eq(target.id))
        .filter(friends::shown_to("users.id", author))
        .exists()
        .await?;

    Ok(shown && policy::may_mention(author, target).await?)
}

async fn rows(post: u64) -> laravel::Result<Vec<PostMention>> {
    Ok(PostMention::query()
        .filter(PostMention::post_id.eq(post))
        .order_by(PostMention::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Makes the rows follow the text, inside the caller's transaction. Returns who was newly
/// linked or named again, for whoever has to be told of a correction.
pub(crate) async fn sync(post: &Post, blocks: &[Block]) -> laravel::Result<Vec<u64>> {
    let mut wanted = named(blocks);
    let author = post.author_id;
    let mut live = 0;
    let mut fresh = Vec::new();
    for mut row in rows(post.id).await? {
        let Some(labels) = wanted.remove(&row.user_id) else {
            if row.removed_at.is_none() {
                update!(row {
                    removed_at: Some(now())
                })
                .await?;
            }
            continue;
        };
        if row.removed_at.is_some() {
            let Some(user) = User::find(row.user_id).await? else {
                continue;
            };
            let known = labels.iter().any(|label| *label == user.name || *label == row.label);
            if !known || !allowed(author, &user).await? {
                continue;
            }
            // A request the author took back may be made anew; an answer already given stands.
            let status = if row.status == MentionStatus::Cancelled {
                MentionStatus::Linked
            } else {
                row.status
            };
            let label = if labels.contains(&row.label) {
                row.label.clone()
            } else {
                user.name.clone()
            };
            update!(row {
                removed_at: None::<Timestamp>,
                status: status,
                label: label,
            })
            .await?;
            fresh.push(row.user_id);
        }
        live += 1;
    }
    for (user_id, labels) in wanted {
        if live >= MAX_MENTIONS {
            break;
        }
        let Some(user) = User::find(user_id).await? else {
            continue;
        };
        // The words have to be the person's name: nothing else is linked to them.
        let Some(label) = labels.into_iter().find(|label| *label == user.name) else {
            continue;
        };
        if !allowed(author, &user).await? {
            continue;
        }
        create!(PostMention {
            post_id: post.id,
            user_id: user_id,
            mention_key: laravel::str::random(16),
            label: label,
            status: MentionStatus::Linked,
        })
        .await?;
        live += 1;
        fresh.push(user_id);
    }
    consent(post).await?;

    Ok(fresh)
}

/// Whether each person may still be linked, asked again as the post goes out: a draft may
/// have named them days before. Whoever may not be becomes words. Call inside the
/// transaction that publishes.
pub(crate) async fn recheck(post: &Post) -> laravel::Result<()> {
    for mut row in rows(post.id).await? {
        if row.removed_at.is_some() || still_allowed(post.author_id, row.user_id).await? {
            continue;
        }
        update!(row {
            removed_at: Some(now())
        })
        .await?;
    }

    Ok(())
}

async fn still_allowed(author: u64, target: u64) -> laravel::Result<bool> {
    match User::find(target).await? {
        Some(user) => allowed(author, &user).await,
        None => Ok(false),
    }
}

/// A public mention waits for the person's consent where they ask for that; with a narrower
/// audience there is nothing to ask. Answers already given stay.
pub(crate) async fn consent(post: &Post) -> laravel::Result<()> {
    let public = Audience::parse(&post.audience) == Some(Audience::Everyone);
    for mut row in rows(post.id).await? {
        let status = match (public, row.status) {
            (true, MentionStatus::Linked)
                if row.user_id != post.author_id && policy::tag_status(row.user_id).await? == TagStatus::Pending =>
            {
                MentionStatus::Pending
            }
            (false, MentionStatus::Pending) => MentionStatus::Linked,
            _ => continue,
        };
        update!(row { status: status }).await?;
    }

    Ok(())
}

/// Tells that people were mentioned in a post that is out. A removed mention, a refused one,
/// somebody who cannot read the post and somebody told of it within the last day get nothing.
pub(crate) async fn signal(post: &Post, only: Option<&[u64]>) -> laravel::Result<()> {
    let quiet_since = now() - NOTICE_GAP_HOURS.hours();
    for mut row in rows(post.id).await? {
        let linked = matches!(
            row.status,
            MentionStatus::Linked | MentionStatus::Pending | MentionStatus::Accepted
        );
        if row.removed_at.is_some()
            || !linked
            || row.user_id == post.author_id
            || only.is_some_and(|only| !only.contains(&row.user_id))
            || row.notified_at.is_some_and(|at| at > quiet_since)
            || !audience::can_read(post, Some(row.user_id)).await?
            // The time between publishing and telling is long enough to change one's mind.
            || !still_allowed(post.author_id, row.user_id).await?
        {
            continue;
        }
        // Somebody told before and named anew in a correction is told again. The gap above keeps
        // that to once a day, and the date keeps the event apart from the earlier one.
        let mut key = format!("post_mention:{}:{}", post.id, row.user_id);
        if only.is_some() && row.notified_at.is_some() {
            key = format!("{key}:{}", &now().to_string()[..10]);
        }
        update!(row {
            notified_at: Some(now())
        })
        .await?;
        let words = words(post, row.user_id).await?;
        let event = Event::new(row.user_id, Kind::PostMention, key, About::Post(post.id))
            .by(post.author_id)
            .on_post(post.id)
            .reading(&words);
        notifications::record(event).await?;
        MentionSignalled {
            post_id: post.id,
            user_id: row.user_id,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// What is known about one mentioned person for one reader.
struct Meant {
    /// Neither their name nor a way to them is shown: a block stands between them and the
    /// reader.
    hidden: bool,
    name: Option<String>,
    handle: Option<String>,
    card: bool,
    cut_from_author: bool,
}

async fn meant(author: u64, user_id: u64, viewer: Option<u64>, told: bool) -> laravel::Result<Meant> {
    // What the author is shown about a reader never gives away that reader's own blocks.
    let hidden = match viewer {
        Some(viewer) if !told && viewer != author && viewer != user_id => blocking::between(viewer, user_id).await?,
        _ => false,
    };
    let user = User::find(user_id).await?.filter(accounts::is_visible);
    let card = match (&user, viewer) {
        (Some(user), Some(viewer)) if told => may_see_card_as_told(user, viewer).await?,
        (Some(user), viewer) => may_see_card(user, viewer).await?,
        (None, _) => false,
    };

    Ok(Meant {
        hidden,
        name: user.map(|user| user.name),
        handle: profiles::find(user_id).await?.map(|profile| profile.handle),
        card,
        cut_from_author: blocking::between(author, user_id).await?,
    })
}

/// Where a place of the text lands once `from..to` holds `length` units instead.
fn moved(at: usize, from: usize, to: usize, length: usize) -> usize {
    if at <= from {
        at
    } else if at >= to {
        at - (to - from) + length
    } else {
        from + (at - from).min(length)
    }
}

/// The words of a post as `viewer` gets them, for excerpts and searches: the stored text names
/// people a block keeps from that reader.
pub async fn words(post: &Post, viewer: u64) -> laravel::Result<String> {
    if !blocking::involves(viewer).await? {
        return Ok(post.plain_text.clone());
    }
    let blocks = super::revisions::blocks_of(post).await?;

    Ok(content::plain_text(&project(post, Some(viewer), false, blocks).await?))
}

/// The blocks as one reader gets them: a mention is a link, or a name, or for a reader with a
/// block against the person neither; who was meant is never sent. Never give the result to an
/// editor.
pub async fn project(
    post: &Post,
    viewer: Option<u64>,
    told: bool,
    mut blocks: Vec<Block>,
) -> laravel::Result<Vec<Block>> {
    let mentioned = named(&blocks);
    if mentioned.is_empty() {
        return Ok(blocks);
    }
    let author = post.author_id;
    let own = !told && viewer == Some(author);
    let held: HashMap<u64, PostMention> = rows(post.id).await?.into_iter().map(|row| (row.user_id, row)).collect();
    let mut people = HashMap::new();
    for user_id in mentioned.keys() {
        people.insert(*user_id, meant(author, *user_id, viewer, told).await?);
    }
    let stand_in = lang::get!("posts.mention_someone");
    let stand_in_length = stand_in.encode_utf16().count();

    content::rewrite(&mut blocks, &mut |text, marks| {
        // From the last to the first, so that the places before stay where they are.
        let mut hidden: Vec<(usize, usize)> = marks
            .iter()
            .filter(|mark| mark.kind == MarkKind::Mention)
            .filter(|mark| {
                mark.user
                    .and_then(|user| people.get(&user))
                    .is_some_and(|person| person.hidden)
            })
            .map(|mark| (mark.from, mark.to))
            .collect();
        hidden.sort_unstable_by(|a, b| b.cmp(a));
        marks.retain(|mark| {
            mark.kind != MarkKind::Mention
                || mark
                    .user
                    .and_then(|user| people.get(&user))
                    .is_some_and(|person| !person.hidden)
        });
        for (from, to) in hidden {
            let mut units: Vec<u16> = text.encode_utf16().collect();
            if to > units.len() || from > to {
                continue;
            }
            units.splice(from..to, stand_in.encode_utf16());
            *text = String::from_utf16_lossy(&units);
            for mark in marks.iter_mut() {
                mark.from = moved(mark.from, from, to, stand_in_length);
                mark.to = moved(mark.to, from, to, stand_in_length);
            }
        }
        let written = text.clone();
        marks.retain_mut(|mark| {
            if mark.kind != MarkKind::Mention {
                return true;
            }
            let Some(user) = mark.user.take() else {
                return false;
            };
            let Some(person) = people.get(&user) else {
                return false;
            };
            let row = held.get(&user).filter(|row| row.removed_at.is_none());
            let words = covered(&written, mark);
            // Only a mention the server accepted marks words as the reader's own name.
            let target = !told && viewer == Some(user) && row.is_some();
            let renamed = person.name.as_ref().filter(|name| **name != words).cloned();
            let linkable = row.is_some_and(|row| {
                matches!(row.status, MentionStatus::Linked | MentionStatus::Accepted)
                    // Nothing but a name of theirs leads to them.
                    && (row.label == words || person.name.as_deref() == Some(words.as_str()))
            }) && person.card
                && !person.cut_from_author
                && person.handle.is_some();
            if !linkable && !own && !target {
                return false;
            }
            let pending = row.is_some_and(|row| row.status == MentionStatus::Pending);
            let reason = (!linkable && (own || target)).then(|| match row.map(|row| row.status) {
                Some(MentionStatus::Pending) => "pending",
                Some(MentionStatus::Declined | MentionStatus::Plain | MentionStatus::Cancelled) => "declined",
                _ => "unavailable",
            });
            mark.seen = Some(Box::new(Seen {
                href: person
                    .handle
                    .as_ref()
                    .filter(|_| linkable)
                    .map(|handle| format!("/u/{handle}")),
                reason,
                me: target,
                renamed: renamed.filter(|_| linkable),
                key: row
                    .filter(|_| target || (own && pending))
                    .map(|row| row.mention_key.clone()),
            }));

            true
        });
    });

    Ok(blocks)
}

/// Somebody offered for a mention.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: u64,
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    /// Pages are not built, so everybody offered is a person.
    pub kind: &'static str,
}

/// The people `author` recently mentioned, newest first.
async fn recent(author: u64) -> laravel::Result<Vec<u64>> {
    let found = PostMention::query()
        .filter(
            col("post_mentions.post_id").is_in(
                db::table("posts")
                    .select(["id"])
                    .filter(col("posts.author_id").eq(author)),
            ),
        )
        .order_by(PostMention::id.desc())
        .limit(100)
        .get()
        .await?;
    let mut ids = Vec::new();
    for row in found.iter() {
        if row.user_id != author && !ids.contains(&row.user_id) {
            ids.push(row.user_id);
        }
    }
    ids.truncate(SUGGESTED * 2);

    Ok(ids)
}

/// People to offer for `query`, or those mentioned lately while there is none. Blocked people
/// and cards out of sight are left out before anything is counted off.
pub async fn suggest(author: u64, query: &str) -> laravel::Result<Vec<Suggestion>> {
    let query: String = query.trim().trim_start_matches('@').chars().take(MAX_QUERY).collect();
    let (mine, theirs) = blocking::hidden_from(author);
    let mut reachable = col("users.id").ne(author)
        & friends::shown_to("users.id", author)
        & !col("users.id").is_in(mine)
        & !col("users.id").is_in(theirs);
    let lately = if query.is_empty() {
        let mut lately = super::coauthors::recent(author).await?;
        for id in recent(author).await? {
            if !lately.contains(&id) {
                lately.push(id);
            }
        }
        if lately.is_empty() {
            return Ok(Vec::new());
        }
        reachable &= col("users.id").is_in(lately.clone());
        lately
    } else {
        reachable &= col("users.name").contains(query.as_str())
            | col("users.id").is_in(
                db::table("profiles")
                    .select(["user_id"])
                    .filter(col("profiles.handle").starts_with(query.as_str())),
            );
        Vec::new()
    };
    // Friends first: they are the ones who usually let themselves be mentioned.
    let friends_first: [Condition; 2] = [
        friends::ids_condition("users.id", author),
        !friends::ids_condition("users.id", author),
    ];
    let mut candidates = Vec::new();
    for group in friends_first {
        let found = User::query()
            .filter(reachable.clone() & group)
            .order_by(User::name)
            .order_by(User::id)
            .limit(50)
            .get()
            .await?;
        candidates.extend(found);
    }
    if !lately.is_empty() {
        candidates.sort_by_key(|user| lately.iter().position(|id| *id == user.id));
    }
    let mut offered = Vec::new();
    for user in candidates {
        if offered.len() == SUGGESTED {
            break;
        }
        if !allowed(author, &user).await? {
            continue;
        }
        let Some(profile) = profiles::find(user.id).await? else {
            continue;
        };
        offered.push(Suggestion {
            id: user.id,
            avatar_url: user.avatar.as_ref().map(|path| format!("{AVATAR_PATH}/{path}")),
            name: user.name,
            handle: profile.handle,
            kind: "person",
        });
    }

    Ok(offered)
}

/// Those of `people` whom `author` cannot link, told before publishing.
pub async fn unreachable(author: u64, people: &[u64]) -> laravel::Result<Vec<u64>> {
    let mut found = Vec::new();
    for id in people.iter().take(MAX_MENTIONS) {
        let reachable = match User::find(*id).await? {
            Some(user) => allowed(author, &user).await?,
            None => false,
        };
        if !reachable {
            found.push(*id);
        }
    }

    Ok(found)
}

/// Which mentions a screen lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Inbox {
    /// Mentions of oneself that wait for an answer.
    #[default]
    Waiting,
    /// Posts that link to oneself.
    Mentioned,
    /// One's own requests nobody answered yet.
    Sent,
}

impl Inbox {
    pub fn parse(value: &str) -> Self {
        match value {
            "mentioned" => Self::Mentioned,
            "sent" => Self::Sent,
            _ => Self::Waiting,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: u64,
    pub post: String,
    pub key: String,
    pub excerpt: String,
    /// The author of the post; in one's own requests, the person asked.
    pub person: PersonSummary,
    pub published_at: Option<Timestamp>,
}

/// Posts that are out, their time to be taken back over.
fn announced() -> Condition {
    col("posts.stage").eq("published") & (col("posts.announce_at").is_null() | col("posts.announce_at").le(now()))
}

fn listed(user: u64, inbox: Inbox) -> Condition {
    let status = match inbox {
        Inbox::Waiting | Inbox::Sent => col("post_mentions.status").eq("pending"),
        Inbox::Mentioned => col("post_mentions.status").eq("linked") | col("post_mentions.status").eq("accepted"),
    };
    let posts = db::table("posts").select(["id"]).filter(announced());
    let posts = match inbox {
        Inbox::Sent => posts.filter(col("posts.author_id").eq(user)),
        // Only what the person may read is listed or counted.
        _ => posts
            .filter(col("posts.author_id").ne(user))
            .filter(audience::readable_by(Some(user))),
    };
    let held = col("post_mentions.removed_at").is_null() & status & col("post_mentions.post_id").is_in(posts);

    match inbox {
        // Nobody stays listed past a block, in either direction.
        Inbox::Sent => held & follows::around("post_mentions.user_id", user),
        _ => col("post_mentions.user_id").eq(user) & held,
    }
}

/// How many mentions wait for this person's answer.
pub async fn waiting(user: u64) -> laravel::Result<u64> {
    PostMention::query().filter(listed(user, Inbox::Waiting)).count().await
}

pub async fn inbox(user: u64, inbox: Inbox, cursor: Option<String>) -> laravel::Result<Scrolled<Entry>> {
    let found = PostMention::query()
        .filter(listed(user, inbox))
        .order_by(PostMention::id.desc())
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = found.next_cursor();
    let mut items = Vec::new();
    for row in found.into_items() {
        let Some(post) = Post::find(row.post_id).await? else {
            continue;
        };
        let other = if inbox == Inbox::Sent {
            row.user_id
        } else {
            post.author_id
        };
        let (Some(person), Some(profile)) = (User::find(other).await?, profiles::find(other).await?) else {
            continue;
        };
        let blocks = project(&post, Some(user), false, revisions::blocks_of(&post).await?).await?;
        items.push(Entry {
            id: row.id,
            excerpt: excerpt(&content::plain_text(&blocks)),
            post: post.public_id,
            key: row.mention_key,
            published_at: post.published_at,
            person: PersonSummary {
                id: person.id,
                name: if inbox == Inbox::Sent { row.label } else { person.name },
                handle: profile.handle,
                avatar_url: None,
            },
        });
    }

    Ok(Scrolled {
        data: items,
        current: cursor,
        next,
    })
}

async fn row(public_id: &str, key: &str) -> laravel::Result<Option<(Post, PostMention)>> {
    let Some(post) = super::find(public_id).await? else {
        return Ok(None);
    };
    let found = PostMention::first_where(PostMention::post_id.eq(post.id) & PostMention::mention_key.eq(key)).await?;

    Ok(found.map(|row| (post, row)))
}

/// The person meant agrees to the link. `false` where there is nothing of theirs to accept.
pub async fn accept(user: u64, public_id: &str, key: &str) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some((_, mut row)) = row(public_id, key).await?.filter(|(_, row)| row.user_id == user) else {
            return Ok(false);
        };
        match row.status {
            MentionStatus::Pending => {
                update!(row {
                    status: MentionStatus::Accepted
                })
                .await?;
                Ok(true)
            }
            // Sent twice.
            MentionStatus::Accepted => Ok(true),
            _ => Ok(false),
        }
    })
    .await
}

/// How a mention was taken down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removed {
    /// The person meant refused the request.
    Declined,
    /// The person meant turned the link back into a plain name.
    Plain,
    /// The author withdrew the request.
    Cancelled,
    NotFound,
}

/// Takes down the link without touching the post: by the person meant at any time, by the
/// author while their request is unanswered.
pub async fn remove(user: u64, public_id: &str, key: &str) -> laravel::Result<Removed> {
    db::transaction(async |_| {
        let Some((post, mut row)) = row(public_id, key).await? else {
            return Ok(Removed::NotFound);
        };
        let status = if row.user_id == user {
            match row.status {
                MentionStatus::Pending | MentionStatus::Declined => MentionStatus::Declined,
                _ => MentionStatus::Plain,
            }
        } else if post.author_id == user && matches!(row.status, MentionStatus::Pending | MentionStatus::Cancelled) {
            MentionStatus::Cancelled
        } else {
            return Ok(Removed::NotFound);
        };
        update!(row { status: status }).await?;

        Ok(match status {
            MentionStatus::Declined => Removed::Declined,
            MentionStatus::Cancelled => Removed::Cancelled,
            _ => Removed::Plain,
        })
    })
    .await
}
