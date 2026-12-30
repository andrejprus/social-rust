//! Repeats of one thing are read once. Posts that carry the same link or the same pictures, in
//! the same language and within a few days of one another, stand in the feed as one card: the
//! earliest of them, or the one the reader prefers, with the others under it. Only what the
//! reader may read takes part, what they wrote themselves is never folded away, and nothing
//! here asks the network anything.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Condition, col};
use laravel::model::create;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::scope::Scope;
use super::{Tab, window};
use crate::domain::friends::{self, PersonSummary};
use crate::domain::posts::{self, audience, links, list, mentions, revisions};
use crate::domain::shared::{self, Source};
use crate::models::{
    FeedChoice, FeedWindow, LinkCard, MediaAsset, Post, PostAttachment, PostFormat, PostLinkCard, PostRevision,
};

/// Repeats further apart than this are told apart: a link shared again much later is news.
const APART_DAYS: i64 = 7;
/// How far back repeats are looked for, and through how many posts at most.
const LOOKED_DAYS: i64 = 30;
const SCANNED: u64 = 500;

pub const SPLIT: &str = "split";
pub const PREFER: &str = "prefer";
pub const ALLOW_COPIES: &str = "allow_copies";
pub const EXPANDED: &str = "expanded";
pub const HIDE_SHELL: &str = "hide_shell";
pub const KINDS: [&str; 5] = [SPLIT, PREFER, ALLOW_COPIES, EXPANDED, HIDE_SHELL];

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// An address as repeats are compared: without what follows who clicked, the place within the
/// page, a leading `www.` and a closing slash.
pub fn link_key(address: &str) -> String {
    let Some(mut url) = links::web(address) else {
        return address.to_owned();
    };
    url.set_fragment(None);
    let kept: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(name, _)| {
            let name = name.to_ascii_lowercase();
            let tracking = ["fbclid", "gclid", "yclid", "msclkid", "igshid", "mc_cid", "mc_eid"];

            !name.starts_with("utm_") && !tracking.contains(&name.as_str())
        })
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect();
    if kept.is_empty() {
        url.set_query(None);
    } else {
        url.query_pairs_mut().clear().extend_pairs(&kept);
    }
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    let port = url.port().map(|port| format!(":{port}")).unwrap_or_default();
    let query = url.query().map(|query| format!("?{query}")).unwrap_or_default();

    format!("{host}{port}{}{query}", url.path().trim_end_matches('/'))
}

/// What two posts have to share to be repeats: the address they are about, or else all of
/// their pictures. Editions in different languages are never the same thing.
pub fn fingerprint(language: &str, address: Option<&str>, pictures: &[Option<String>]) -> Option<String> {
    if let Some(address) = address {
        return Some(format!("{language}|link:{}", link_key(address)));
    }
    // A picture nothing is known of matches nothing.
    let mut hashes: Vec<&str> = pictures.iter().map(Option::as_deref).collect::<Option<_>>()?;
    if hashes.is_empty() {
        return None;
    }
    hashes.sort_unstable();

    Some(format!("{language}|media:{}", hashes.join(",")))
}

/// The keys of these posts, for those that can be a repeat of anything. A poll collects its
/// own votes, so it stands alone.
pub async fn keys(posts: &[Post]) -> laravel::Result<HashMap<u64, String>> {
    let posts: Vec<&Post> = posts.iter().filter(|post| post.format != PostFormat::Poll).collect();
    let ids: Vec<u64> = posts.iter().map(|post| post.id).collect();
    let revisions: HashMap<u64, PostRevision> = PostRevision::query()
        .filter(
            PostRevision::id.is_in(
                posts
                    .iter()
                    .filter_map(|post| post.current_revision_id)
                    .collect::<Vec<_>>(),
            ),
        )
        .get()
        .await?
        .iter()
        .map(|revision| (revision.id, revision.clone()))
        .collect();
    let attachments = PostAttachment::query()
        .filter(PostAttachment::post_id.is_in(ids.clone()))
        .get()
        .await?;
    let hashes: HashMap<u64, Option<String>> = MediaAsset::query()
        .filter(MediaAsset::id.is_in(attachments.iter().map(|row| row.media_asset_id).collect::<Vec<_>>()))
        .get()
        .await?
        .iter()
        .map(|asset| (asset.id, asset.content_hash.clone()))
        .collect();
    let mut pictures: HashMap<u64, Vec<Option<String>>> = HashMap::new();
    for row in attachments.iter() {
        pictures
            .entry(row.post_id)
            .or_default()
            .push(hashes.get(&row.media_asset_id).cloned().flatten());
    }

    // The address each post is about: the one its author put on the card, or the only one.
    let mut addresses: HashMap<u64, String> = HashMap::new();
    for post in &posts {
        let address = match &post.canonical_url {
            Some(address) => Some(address.clone()),
            None => {
                let found = post
                    .current_revision_id
                    .and_then(|id| revisions.get(&id))
                    .map(|revision| links::of(&revisions::parse(revision)))
                    .unwrap_or_default();
                <[String; 1]>::try_from(found).ok().map(|[only]| only)
            }
        };
        if let Some(address) = address {
            addresses.insert(post.id, address);
        }
    }
    // Where a short address leads is known from what was stored when its card was made.
    let own: HashMap<u64, u64> = PostLinkCard::query()
        .filter(PostLinkCard::post_id.is_in(ids))
        .get()
        .await?
        .iter()
        .map(|row| (row.post_id, row.link_card_id))
        .collect();
    let url_key = |url: &str| audience::hex(&Sha256::digest(url.as_bytes()));
    let cards = LinkCard::query()
        .filter(
            col("link_cards.url_key").is_in(addresses.values().map(|url| url_key(url)).collect::<Vec<_>>())
                | col("link_cards.id").is_in(own.values().copied().collect::<Vec<_>>()),
        )
        .get()
        .await?;
    let by_key: HashMap<&str, &LinkCard> = cards.iter().map(|card| (card.url_key.as_str(), card)).collect();
    let by_id: HashMap<u64, &LinkCard> = cards.iter().map(|card| (card.id, card)).collect();

    Ok(posts
        .iter()
        .filter_map(|post| {
            let address = addresses.get(&post.id).map(|address| {
                let card = post
                    .canonical_url
                    .as_ref()
                    .and_then(|_| own.get(&post.id))
                    .and_then(|id| by_id.get(id))
                    .or_else(|| by_key.get(url_key(address).as_str()));

                // What the page declares as its own address counts over where a request ended.
                card.and_then(|card| card.declared_url.as_deref().or(card.final_url.as_deref()))
                    .unwrap_or(address)
            });
            let pictures = pictures.get(&post.id).map_or(&[][..], Vec::as_slice);

            fingerprint(&post.language, address, pictures).map(|key| (post.id, key))
        })
        .collect())
}

/// One post as stacking sees it.
#[derive(Clone, Debug)]
pub struct Copy {
    pub post: u64,
    pub author: u64,
    pub at: Timestamp,
    pub key: String,
}

/// What a reader decided about stacks.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Choices {
    /// Posts that are not to be stacked with anything.
    pub split: HashSet<u64>,
    /// Single copies kept out of the feed.
    pub hidden: HashSet<u64>,
    /// The copy to show on top, by what the copies share.
    pub preferred: HashMap<String, u64>,
    /// Authors whose copies all stand on their own.
    pub copies_of: HashSet<u64>,
    /// Stacks left open.
    pub expanded: HashSet<String>,
}

impl Choices {
    /// [`of`](Self::of) for reading the feed.
    pub async fn cached(viewer: u64) -> laravel::Result<Self> {
        let sources = [Source::Own(viewer)];

        shared::remember(viewer, "stack-choices", &sources, shared::CHOICES_MINUTES, || {
            Self::of(viewer)
        })
        .await
    }

    pub async fn of(viewer: u64) -> laravel::Result<Self> {
        let mut choices = Self::default();
        for row in FeedChoice::query()
            .filter(FeedChoice::user_id.eq(viewer))
            .get()
            .await?
            .iter()
        {
            match row.kind.as_str() {
                SPLIT => _ = choices.split.insert(row.post_id),
                HIDE_SHELL => _ = choices.hidden.insert(row.post_id),
                PREFER => _ = choices.preferred.insert(row.cluster_key.clone(), row.post_id),
                ALLOW_COPIES => {
                    if let Some(author) = row.cluster_key.strip_prefix("author:").and_then(|id| id.parse().ok()) {
                        choices.copies_of.insert(author);
                    }
                }
                EXPANDED => _ = choices.expanded.insert(row.cluster_key.clone()),
                _ => {}
            }
        }

        Ok(choices)
    }
}

/// Repeats shown as one card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    pub key: String,
    /// The one on the card.
    pub lead: u64,
    /// The earliest of them.
    pub original: u64,
    /// Every one of them, the earliest first.
    pub members: Vec<u64>,
    /// Those that stand under the lead instead of on their own.
    pub folded: Vec<u64>,
}

/// The stacks among `copies`. What the reader wrote is never folded away.
pub fn stacks(mut copies: Vec<Copy>, choices: &Choices, viewer: u64) -> Vec<Stack> {
    copies.retain(|copy| {
        !choices.split.contains(&copy.post)
            && !choices.hidden.contains(&copy.post)
            && !choices.copies_of.contains(&copy.author)
    });
    copies.sort_by(|a, b| (&a.key, a.at, a.post).cmp(&(&b.key, b.at, b.post)));
    let mut found = Vec::new();
    let mut from = 0;
    while from < copies.len() {
        let first = &copies[from];
        let mut to = from + 1;
        while to < copies.len() && copies[to].key == first.key && copies[to].at <= first.at + (APART_DAYS * 24).hours()
        {
            to += 1;
        }
        let run = &copies[from..to];
        from = to;
        if run.len() < 2 {
            continue;
        }
        let lead = choices
            .preferred
            .get(&first.key)
            .copied()
            .filter(|post| run.iter().any(|copy| copy.post == *post))
            .unwrap_or(first.post);
        let folded: Vec<u64> = run
            .iter()
            .filter(|copy| copy.post != lead && copy.author != viewer)
            .map(|copy| copy.post)
            .collect();
        if folded.is_empty() {
            continue;
        }
        found.push(Stack {
            key: first.key.clone(),
            lead,
            original: first.post,
            members: run.iter().map(|copy| copy.post).collect(),
            folded,
        });
    }

    found
}

/// The stacks of each feed, out of the recent posts it shows.
pub(super) async fn of_feeds(scope: &Scope, choices: &Choices) -> laravel::Result<[Vec<Stack>; 4]> {
    let mut found: [Vec<Stack>; 4] = Default::default();
    let viewer = scope.viewer;
    // As of the moment the list is read at: a copy that came out after it must neither lead
    // a stack nor be offered under one.
    let as_of = scope.as_of;
    // What one feed keeps out may still stack in another, so every feed's own mutes and
    // rules are asked: together here, and feed by feed below.
    let wanted = Tab::EVERY
        .into_iter()
        .fold(laravel::db::any(std::iter::empty::<Condition>()), |wanted, tab| {
            wanted | (scope.sources(tab) & scope.allowed(tab))
        });
    let recent: Vec<Post> = Post::query()
        .filter(
            window::readable(viewer, as_of)
                & wanted
                & col("posts.published_at").gt(as_of - (LOOKED_DAYS * 24).hours())
                & (col("posts.canonical_url").is_not_null()
                    | col("posts.format").is_in(vec!["image", "mixed"])
                    | col("posts.current_revision_id").is_in(
                        // The stored blocks, so that an address behind words counts as a
                        // written one does.
                        db::table("post_revisions")
                            .select(["id"])
                            .filter(col("post_revisions.blocks").contains("http")),
                    )),
        )
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(SCANNED)
        .get()
        .await?
        .into_iter()
        .collect();
    let keys = keys(&recent).await?;
    let copies: Vec<Copy> = recent
        .iter()
        .filter_map(|post| {
            Some(Copy {
                post: post.id,
                author: post.author_id,
                at: post.published_at?,
                key: keys.get(&post.id)?.clone(),
            })
        })
        .collect();
    let mut shared = HashSet::new();
    let mut once = HashSet::new();
    for copy in &copies {
        if !once.insert(copy.key.as_str()) {
            shared.insert(copy.key.clone());
        }
    }
    // Most feeds repeat nothing, and then there is nothing more to ask.
    if shared.is_empty() {
        return Ok(found);
    }
    let copies: Vec<Copy> = copies.into_iter().filter(|copy| shared.contains(&copy.key)).collect();
    for (stacked, tab) in found.iter_mut().zip(Tab::EVERY) {
        let held: HashSet<u64> = Post::query()
            .filter(
                col("posts.id").is_in(copies.iter().map(|copy| copy.post).collect::<Vec<_>>())
                    & scope.sources(tab)
                    & scope.allowed(tab),
            )
            .get()
            .await?
            .iter()
            .map(|post| post.id)
            .collect();
        let within = copies
            .iter()
            .filter(|copy| held.contains(&copy.post))
            .cloned()
            .collect();
        *stacked = stacks(within, choices, viewer);
    }

    Ok(found)
}

/// One of the posts of a stack as the card lists it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub id: String,
    pub author: PersonSummary,
    pub published_at: Option<Timestamp>,
    /// What its author wrote beside the link or the pictures.
    pub note: String,
    pub original: bool,
    /// The one on the card.
    pub shown: bool,
    pub own: bool,
}

#[derive(Debug, Serialize)]
pub struct Stacked {
    pub versions: Vec<Version>,
    /// Different people among them.
    pub people: usize,
    /// Left open by the reader.
    pub expanded: bool,
}

/// The words of a post without the addresses written in it.
fn note(words: &str) -> String {
    let mut words = words.to_owned();
    for address in links::extract(&words.clone()) {
        words = words.replace(address, "");
    }

    list::excerpt(
        words
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim_end_matches(':'),
    )
}

/// What the card of `stack` tells of the posts in it; each is read under the reader's rights
/// of this moment, out of those that were out when the list was read.
pub(super) async fn told(scope: &Scope, stack: &Stack) -> laravel::Result<Option<Stacked>> {
    let held: Vec<Post> = Post::query()
        .filter(col("posts.id").is_in(stack.members.clone()) & window::readable(scope.viewer, scope.as_of))
        .order_by(Post::published_at)
        .order_by(Post::id)
        .get()
        .await?
        .into_iter()
        .collect();
    let mut versions = Vec::new();
    let mut people = HashSet::new();
    for post in held {
        let Some(author) = friends::summary(scope.viewer, post.author_id).await? else {
            continue;
        };
        people.insert(post.author_id);
        versions.push(Version {
            id: post.public_id.clone(),
            author,
            published_at: post.published_at,
            note: note(&mentions::words(&post, scope.viewer).await?),
            original: post.id == stack.original,
            shown: post.id == stack.lead,
            own: post.author_id == scope.viewer,
        });
    }

    Ok((versions.len() > 1).then(|| Stacked {
        versions,
        people: people.len(),
        expanded: scope.choices.expanded.contains(&stack.key),
    }))
}

/// Makes or, with `on` false, takes back one decision about the stack `public_id` is in.
/// `false` where there is no such post for this reader, or it can be no repeat of anything.
pub async fn choose(viewer: u64, kind: &str, public_id: &str, on: bool) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(viewer), async {
        if !KINDS.contains(&kind) || window::linked(viewer, public_id).await?.is_none() {
            return Ok(false);
        }
        let Some(post) = posts::find(public_id).await? else {
            return Ok(false);
        };
        let key = match kind {
            ALLOW_COPIES => format!("author:{}", post.author_id),
            _ => match keys(std::slice::from_ref(&post)).await?.remove(&post.id) {
                Some(key) => key,
                None => return Ok(false),
            },
        };
        // Nobody hides or releases their own: it is never folded away.
        if post.author_id == viewer && matches!(kind, ALLOW_COPIES | HIDE_SHELL) {
            return Ok(false);
        }
        db::transaction(async |_| {
            let held = || {
                FeedChoice::query()
                    .filter(FeedChoice::user_id.eq(viewer))
                    .filter(col("feed_choices.kind").eq(kind.to_owned()))
                    .filter(col("feed_choices.cluster_key").eq(key.clone()))
            };
            match (on, kind) {
                // One holds for the whole stack, whichever copy it is said on.
                (false, PREFER | EXPANDED | ALLOW_COPIES) => _ = held().delete().await?,
                (false, _) => {
                    _ = held().filter(FeedChoice::post_id.eq(post.id)).delete().await?;
                }
                (true, _) => {
                    if matches!(kind, PREFER | EXPANDED | ALLOW_COPIES) {
                        held().filter(FeedChoice::post_id.ne(post.id)).delete().await?;
                    }
                    FeedChoice::first_or_create(
                        FeedChoice::user_id.eq(viewer)
                            & col("feed_choices.kind").eq(kind.to_owned())
                            & col("feed_choices.cluster_key").eq(key.clone())
                            & FeedChoice::post_id.eq(post.id),
                        create!(FeedChoice {
                            user_id: viewer,
                            kind: kind.to_owned(),
                            cluster_key: key.clone(),
                            post_id: post.id,
                        }),
                    )
                    .await?;
                }
            }

            // An order kept from before the choice does not hold the posts it releases.
            if kind != EXPANDED {
                forget_orders(viewer).await?;
            }

            Ok(true)
        })
        .await
    })
    .await
}

async fn forget_orders(viewer: u64) -> laravel::Result<()> {
    FeedWindow::query()
        .filter(FeedWindow::user_id.eq(viewer))
        .delete()
        .await?;

    Ok(())
}

/// One decision as the settings list it.
#[derive(Debug, Serialize)]
pub struct Listed {
    pub id: u64,
    pub kind: String,
    /// Empty where the post may not be read any more.
    pub author: String,
    pub excerpt: String,
}

/// The reader's standing decisions; which stacks are open is not one.
pub async fn decisions(viewer: u64) -> laravel::Result<Vec<Listed>> {
    let rows = FeedChoice::query()
        .filter(FeedChoice::user_id.eq(viewer))
        .filter(col("feed_choices.kind").ne(EXPANDED))
        .order_by(FeedChoice::id.desc())
        .limit(100)
        .get()
        .await?;
    let mut found = Vec::new();
    for row in rows.into_iter() {
        let post = Post::query()
            .filter(col("posts.id").eq(row.post_id) & window::readable(viewer, now()))
            .first()
            .await?;
        let (author, excerpt) = match post {
            Some(post) => (
                friends::summary(viewer, post.author_id)
                    .await?
                    .map(|person| person.name)
                    .unwrap_or_default(),
                list::excerpt(&mentions::words(&post, viewer).await?),
            ),
            None => Default::default(),
        };
        found.push(Listed {
            id: row.id,
            kind: row.kind.clone(),
            author,
            excerpt,
        });
    }

    Ok(found)
}

/// Takes one of the reader's decisions back; `false` if it is not theirs.
pub async fn forget(viewer: u64, id: u64) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(viewer), async {
        let row = FeedChoice::first_where(FeedChoice::id.eq(id) & FeedChoice::user_id.eq(viewer)).await?;
        let Some(row) = row else {
            return Ok(false);
        };
        row.delete().await?;
        forget_orders(viewer).await?;

        Ok(true)
    })
    .await
}
