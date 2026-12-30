//! Which signs a post offers. A post keeps the set it was published with; a dated assignment
//! only changes what the picker shows between its two times. What is read here says nothing
//! of who may see what, and so is the same for every reader.

use std::collections::{BTreeMap, HashMap};

use laravel::model::{create, update};
use serde::{Deserialize, Serialize};

use super::{builtin, token};
use crate::domain::shared::{self, Source};
use crate::models::{Post, PostFormat, PostReactionSet, PostTopic, ReactionItem, ReactionSet, ReactionSetAssignment};

/// The name of a kind of post, as sets list them.
pub fn kind(format: PostFormat) -> &'static str {
    match format {
        PostFormat::Text => "text",
        PostFormat::Image => "image",
        PostFormat::Mixed => "mixed",
        PostFormat::Poll => "poll",
    }
}

/// A sign of a made set, as a browser draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sign {
    pub label: String,
    pub image: String,
}

pub fn image_address(item: u64) -> String {
    format!("/reaction-items/{item}/image")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Published {
    id: u64,
    key: String,
    version: i64,
    /// The kinds of post and the topic it is meant for.
    kinds: String,
    section: String,
    multiple: bool,
    /// What the picker shows, the quick bar first.
    offered: Vec<String>,
    /// Every sign of it, the retired ones too: they stay on what they were given to.
    signs: Vec<(String, Sign)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Given {
    set: u64,
    section: String,
    kind: String,
    starts: i64,
    ends: Option<i64>,
    id: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Shelf {
    sets: Vec<Published>,
    assignments: Vec<Given>,
}

fn given(row: &ReactionSetAssignment) -> Given {
    Given {
        set: row.set_id,
        section: row.section.clone(),
        kind: row.post_type.clone(),
        starts: row.starts_at.as_second(),
        ends: row.ends_at.map(|at| at.as_second()),
        id: row.id,
    }
}

/// The order of items in a picker: the quick bar first, then as they were added.
pub fn offer_order(item: &ReactionItem) -> (bool, i64, i64, u64) {
    (
        item.quick_position.is_none(),
        item.quick_position.unwrap_or_default(),
        item.position,
        item.id,
    )
}

async fn load() -> laravel::Result<Shelf> {
    let sets: Vec<ReactionSet> = ReactionSet::query()
        .filter(ReactionSet::published_at.is_not_null())
        .order_by(ReactionSet::id)
        .get()
        .await?
        .into_iter()
        .collect();
    if sets.is_empty() {
        return Ok(Shelf::default());
    }
    let mut items: Vec<ReactionItem> = ReactionItem::query()
        .filter(ReactionItem::set_id.is_in(sets.iter().map(|set| set.id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .collect();
    items.sort_by_key(offer_order);
    let sets = sets
        .iter()
        .map(|set| {
            let own = || items.iter().filter(|item| item.set_id == set.id);
            let number = set.id as i64;

            Published {
                id: set.id,
                key: set.key.clone(),
                version: set.version,
                kinds: set.post_types.clone(),
                section: set.section.clone(),
                multiple: set.allows_multiple,
                offered: own()
                    .filter(|item| item.retired_at.is_none())
                    .map(|item| token(number, &item.key))
                    .collect(),
                signs: own()
                    .map(|item| {
                        let sign = Sign {
                            label: item.label.clone(),
                            image: image_address(item.id),
                        };
                        (token(number, &item.key), sign)
                    })
                    .collect(),
            }
        })
        .collect();
    let assignments = ReactionSetAssignment::query()
        .order_by(ReactionSetAssignment::id)
        .get()
        .await?
        .iter()
        .map(given)
        .collect();

    Ok(Shelf { sets, assignments })
}

async fn shelf() -> laravel::Result<Shelf> {
    let sources = [Source::ReactionSets];

    shared::remember(
        shared::EVERYONE,
        "reaction-shelf",
        &sources,
        shared::CHOICES_MINUTES,
        load,
    )
    .await
}

/// Every sign of every published set by its token, for a browser to draw them.
pub async fn catalogue() -> laravel::Result<BTreeMap<String, Sign>> {
    Ok(shelf().await?.sets.into_iter().flat_map(|set| set.signs).collect())
}

/// The assignment that counts among those that fit: one for a topic of the post before one for
/// any, then the latest.
fn chosen<'a>(fitting: impl Iterator<Item = &'a Given>) -> Option<&'a Given> {
    fitting.max_by_key(|given| (!given.section.is_empty(), given.starts, given.id))
}

fn fits(given: &Given, kind: &str, topics: &[String]) -> bool {
    given.kind == kind && (given.section.is_empty() || topics.contains(&given.section))
}

async fn topics(post: u64) -> laravel::Result<Vec<String>> {
    Ok(PostTopic::query()
        .filter(PostTopic::post_id.eq(post))
        .get()
        .await?
        .iter()
        .map(|row| row.topic.clone())
        .collect())
}

/// Whether a version still serves posts of this kind.
fn serves(post_types: &str, kind: &str) -> bool {
    post_types.split(',').any(|served| served == kind)
}

/// The set new posts of this kind and topics keep now: the latest published version of the
/// assigned set that is still meant for them.
async fn lasting(kind: &str, topics: &[String]) -> laravel::Result<Option<u64>> {
    let now = laravel::now().timestamp().as_second();
    let lasting: Vec<Given> = ReactionSetAssignment::query()
        .filter(ReactionSetAssignment::post_type.eq(kind))
        .filter(ReactionSetAssignment::ends_at.is_null())
        .get()
        .await?
        .iter()
        .map(given)
        .filter(|given| given.starts <= now)
        .collect();
    let Some(found) = chosen(lasting.iter().filter(|given| fits(given, kind, topics))) else {
        return Ok(None);
    };
    let Some(assigned) = ReactionSet::find(found.set).await? else {
        return Ok(None);
    };
    // A republished set takes over for the posts that come after.
    let versions: Vec<ReactionSet> = ReactionSet::query()
        .filter(ReactionSet::key.eq(assigned.key.clone()))
        .filter(ReactionSet::published_at.is_not_null())
        .order_by(ReactionSet::version.desc())
        .get()
        .await?
        .into_iter()
        .collect();

    Ok(versions
        .iter()
        .find(|set| serves(&set.post_types, kind) && set.section == found.section)
        .map(|set| set.id))
}

/// Keeps with a post being published the set for posts of its kind and topics. Call inside
/// the transaction that publishes it. A post published again keeps its set while that one
/// still fits what the post has become.
pub async fn pin(post: &Post) -> laravel::Result<()> {
    let kind = kind(post.format);
    let topics = topics(post.id).await?;
    let held = PostReactionSet::first_where(PostReactionSet::post_id.eq(post.id)).await?;
    if let Some(held) = &held
        && ReactionSet::find(held.set_id).await?.is_some_and(|set| {
            serves(&set.post_types, kind) && (set.section.is_empty() || topics.contains(&set.section))
        })
    {
        return Ok(());
    }
    match (held, lasting(kind, &topics).await?) {
        (Some(mut row), Some(set)) => {
            update!(row { set_id: set }).await?;
        }
        (Some(row), None) => {
            row.delete().await?;
        }
        (None, Some(set)) => {
            create!(PostReactionSet {
                post_id: post.id,
                set_id: set,
            })
            .await?;
        }
        (None, None) => {}
    }

    Ok(())
}

/// What one post offers now.
#[derive(Clone, Debug)]
pub struct Offer {
    /// The tokens of the signs, the quick bar first.
    pub tokens: Vec<String>,
    /// The set takes several signs from one reader.
    pub multiple: bool,
    /// The signs are those of the built-in set.
    pub built_in: bool,
}

impl Default for Offer {
    fn default() -> Self {
        Self {
            tokens: builtin::KEYS.iter().map(|key| (*key).to_owned()).collect(),
            multiple: false,
            built_in: true,
        }
    }
}

/// The posts and replies of one request share this, each post having its own answer.
pub async fn of(post: &Post) -> laravel::Result<Offer> {
    let shelf = shelf().await?;
    if shelf.sets.is_empty() {
        return Ok(Offer::default());
    }
    let by_id: HashMap<u64, &Published> = shelf.sets.iter().map(|set| (set.id, set)).collect();
    let now = laravel::now().timestamp().as_second();
    let dated: Vec<&Given> = shelf
        .assignments
        .iter()
        .filter(|given| given.kind == kind(post.format))
        .filter(|given| given.starts <= now && given.ends.is_some_and(|ends| now < ends))
        .collect();
    let topics = if dated.iter().any(|given| !given.section.is_empty()) {
        topics(post.id).await?
    } else {
        Vec::new()
    };
    let fitting = dated
        .into_iter()
        .filter(|given| fits(given, kind(post.format), &topics));
    let holiday = chosen(fitting).and_then(|given| {
        let assigned = by_id.get(&given.set)?;

        shelf
            .sets
            .iter()
            .filter(|set| set.key == assigned.key && set.section == given.section)
            .filter(|set| serves(&set.kinds, kind(post.format)))
            .max_by_key(|set| set.version)
    });
    let set = match holiday {
        Some(set) => Some(set),
        None => PostReactionSet::first_where(PostReactionSet::post_id.eq(post.id))
            .await?
            .and_then(|pinned| by_id.get(&pinned.set_id).copied()),
    };

    Ok(match set {
        Some(set) if !set.offered.is_empty() => Offer {
            tokens: set.offered.clone(),
            multiple: set.multiple,
            built_in: false,
        },
        _ => Offer::default(),
    })
}
