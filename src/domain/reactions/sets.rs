//! Designing sets of signs and giving them to posts. Only the designers named in the
//! configuration do either. A published version keeps its words for good: a change is made in
//! the next version, and what was given under the old one stays as it was.

use std::collections::HashSet;

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::storage;
use laravel::time::Timestamp;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;

use super::assets::{self, Badge};
use super::offer::{self, kind};
use crate::config::reaction_sets::ReactionSetsConfig;
use crate::domain::comments::blocked_with;
use crate::domain::media;
use crate::domain::onboarding;
use crate::domain::posts::audience;
use crate::domain::shared::{self, Source};
use crate::models::{MEDIA_DISK, Post, PostReactionSet, ReactionItem, ReactionSet, ReactionSetAssignment, User};

pub const KINDS: [&str; 4] = ["text", "image", "mixed", "poll"];
pub const MAX_NAME: usize = 60;
pub const MAX_LABEL: usize = 24;
pub const MAX_ITEMS: usize = 12;
pub const MAX_QUICK: usize = 6;
/// Posts listed as still being on an older version.
pub const OLD_SHOWN: u64 = 20;

pub fn is_editor(user: &User) -> bool {
    laravel::config()
        .section::<ReactionSetsConfig>()
        .editors
        .contains(&user.email.to_lowercase())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Name,
    Section,
    Kinds,
    Label,
    Neutral,
    Published,
    NotPublished,
    Closed,
    Full,
    Picture(assets::Refusal),
    Repeated,
    Alike,
    TooFew,
    LastSign,
    Quick,
    Window,
    Kind,
}

pub type Done<T> = laravel::Result<Result<T, Refused>>;

/// What the designer says a set is.
pub struct Description {
    pub name: String,
    pub section: String,
    pub post_types: Vec<String>,
    pub allows_multiple: bool,
}

struct Told {
    name: String,
    section: String,
    post_types: String,
    allows_multiple: bool,
}

fn told(description: &Description) -> Result<Told, Refused> {
    let name = description.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(Refused::Name);
    }
    let section = description.section.trim();
    if !section.is_empty() && !onboarding::offered_interests().iter().any(|topic| topic == section) {
        return Err(Refused::Section);
    }
    let post_types: Vec<&str> = KINDS
        .iter()
        .copied()
        .filter(|kind| description.post_types.iter().any(|chosen| chosen == kind))
        .collect();
    if post_types.is_empty()
        || description
            .post_types
            .iter()
            .any(|chosen| !KINDS.contains(&chosen.as_str()))
    {
        return Err(Refused::Kinds);
    }

    Ok(Told {
        name: name.to_owned(),
        section: section.to_owned(),
        post_types: post_types.join(","),
        allows_multiple: description.allows_multiple,
    })
}

async fn changed() -> laravel::Result<()> {
    shared::changed(Source::ReactionSets).await
}

pub async fn find(id: u64) -> laravel::Result<Option<ReactionSet>> {
    ReactionSet::find(id).await
}

pub async fn item(id: u64) -> laravel::Result<Option<ReactionItem>> {
    ReactionItem::find(id).await
}

/// The newest version of every set, newest first, for those who make them.
pub async fn latest() -> laravel::Result<Vec<ReactionSet>> {
    let all: Vec<ReactionSet> = ReactionSet::query()
        .order_by(ReactionSet::id.desc())
        .get()
        .await?
        .into_iter()
        .collect();
    let newer = |set: &ReactionSet| {
        all.iter()
            .any(|other| other.key == set.key && other.version > set.version)
    };
    let kept: Vec<bool> = all.iter().map(|set| !newer(set)).collect();

    Ok(all
        .into_iter()
        .zip(kept)
        .filter_map(|(set, keep)| keep.then_some(set))
        .collect())
}

pub async fn items(set: u64) -> laravel::Result<Vec<ReactionItem>> {
    let mut items: Vec<ReactionItem> = ReactionItem::query()
        .filter(ReactionItem::set_id.eq(set))
        .get()
        .await?
        .into_iter()
        .collect();
    items.sort_by_key(offer::offer_order);

    Ok(items)
}

/// The versions of one set, the newest first.
pub async fn versions(key: &str) -> laravel::Result<Vec<ReactionSet>> {
    Ok(ReactionSet::query()
        .filter(ReactionSet::key.eq(key.to_owned()))
        .order_by(ReactionSet::version.desc())
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Starts a set. `request` names this one attempt, so sending it twice makes one set.
pub async fn create(editor: u64, description: &Description, request: &str) -> Done<u64> {
    let told = match told(description) {
        Ok(told) => told,
        Err(refused) => return Ok(Err(refused)),
    };
    let key: String = format!("{editor}-{request}");
    let held = || async {
        ReactionSet::query()
            .filter(ReactionSet::key.eq(key.clone()))
            .filter(ReactionSet::version.eq(1_i64))
            .first()
            .await
    };
    if let Some(set) = held().await? {
        return Ok(Ok(set.id));
    }
    let made = create!(ReactionSet {
        key: key.clone(),
        version: 1_i64,
        name: told.name,
        section: told.section,
        post_types: told.post_types,
        allows_multiple: told.allows_multiple,
        created_by: Some(editor),
    })
    .await;
    let id = match made {
        Ok(set) => set.id,
        // The same attempt arriving at the same moment was first.
        Err(error) => match held().await? {
            Some(set) => set.id,
            None => return Err(error),
        },
    };
    changed().await?;

    Ok(Ok(id))
}

/// Changes what an unpublished set says of itself.
pub async fn describe(set: &mut ReactionSet, description: &Description, neutral: Option<&str>) -> Done<()> {
    if set.published_at.is_some() {
        return Ok(Err(Refused::Published));
    }
    let told = match told(description) {
        Ok(told) => told,
        Err(refused) => return Ok(Err(refused)),
    };
    let neutral = neutral.map(str::trim).filter(|key| !key.is_empty());
    if let Some(key) = neutral
        && !items(set.id).await?.iter().any(|item| item.key == key)
    {
        return Ok(Err(Refused::Neutral));
    }
    update!(set {
        name: told.name,
        section: told.section,
        post_types: told.post_types,
        allows_multiple: told.allows_multiple,
        neutral_key: neutral.map(str::to_owned),
    })
    .await?;
    changed().await?;

    Ok(Ok(()))
}

fn caption(label: &str) -> Option<String> {
    let label = label.trim();

    (!label.is_empty() && label.chars().count() <= MAX_LABEL).then(|| label.to_owned())
}

/// The badge of each item, as it looks small.
async fn small_badges(items: &[ReactionItem]) -> laravel::Result<Vec<Vec<u8>>> {
    let disk = storage::disk(MEDIA_DISK)?;
    let mut found = Vec::new();
    for item in items {
        // A file that is gone leaves nothing to tell the new one from.
        if disk.exists(&item.image_path).await?
            && let Some(small) = assets::small_of(&disk.get(&item.image_path).await?)
        {
            found.push(small);
        }
    }

    Ok(found)
}

/// Adds a sign with its badge to an unpublished set that is still open. Answers with what the
/// check of the picture found worth saying.
pub async fn add_item(set: &ReactionSet, label: &str, bytes: Vec<u8>) -> Done<Vec<&'static str>> {
    if set.published_at.is_some() {
        return Ok(Err(Refused::Published));
    }
    if set.closed_at.is_some() {
        return Ok(Err(Refused::Closed));
    }
    let Some(label) = caption(label) else {
        return Ok(Err(Refused::Label));
    };
    let held = items(set.id).await?;
    if held.len() >= MAX_ITEMS {
        return Ok(Err(Refused::Full));
    }
    let checked = tokio::task::spawn_blocking(move || assets::check(&bytes))
        .await
        .map_err(std::io::Error::other)?;
    let Badge {
        bytes,
        hash,
        small,
        warnings,
    } = match checked {
        Ok(badge) => badge,
        Err(refusal) => return Ok(Err(Refused::Picture(refusal))),
    };
    if held.iter().any(|item| item.image_hash == hash) {
        return Ok(Err(Refused::Repeated));
    }
    if small_badges(&held)
        .await?
        .iter()
        .any(|other| assets::alike(&small, other))
    {
        return Ok(Err(Refused::Alike));
    }
    let path = format!("badges/{}.png", laravel::str::random(24));
    storage::disk(MEDIA_DISK)?.put(&path, bytes).await?;
    let position = held.iter().map(|item| item.position).max().unwrap_or(0) + 1;
    let made = create!(ReactionItem {
        set_id: set.id,
        key: laravel::str::random(8),
        label: label,
        image_path: path.clone(),
        image_hash: hash,
        warnings: warnings.join(","),
        position: position,
    })
    .await;
    // A row that could not be written must not leave a file behind.
    if made.is_err() {
        media::delete_files([path]).await?;
    }
    made?;
    changed().await?;

    Ok(Ok(warnings))
}

pub async fn relabel(set: &ReactionSet, item: &mut ReactionItem, label: &str) -> Done<()> {
    if set.published_at.is_some() {
        return Ok(Err(Refused::Published));
    }
    let Some(label) = caption(label) else {
        return Ok(Err(Refused::Label));
    };
    update!(item { label: label }).await?;
    changed().await?;

    Ok(Ok(()))
}

/// Takes a sign out. From an unpublished set it is deleted; from a published one it is
/// retired: no longer offered, but still counted and shown where it was given.
pub async fn remove_item(set: &mut ReactionSet, mut item: ReactionItem) -> Done<()> {
    if set.published_at.is_none() {
        let path = item.image_path.clone();
        if set.neutral_key.as_deref() == Some(item.key.as_str()) {
            update!(set {
                neutral_key: None::<String>
            })
            .await?;
        }
        item.delete().await?;
        let shared_file = ReactionItem::query()
            .filter(ReactionItem::image_path.eq(path.clone()))
            .exists()
            .await?;
        if !shared_file {
            media::delete_files([path]).await?;
        }
    } else if item.retired_at.is_none() {
        let left = items(set.id)
            .await?
            .iter()
            .filter(|other| other.retired_at.is_none() && other.id != item.id)
            .count();
        if set.neutral_key.as_deref() == Some(item.key.as_str()) || left == 0 {
            return Ok(Err(Refused::LastSign));
        }
        update!(item {
            retired_at: Some(laravel::now().timestamp()),
            quick_position: None::<i64>,
        })
        .await?;
    }
    changed().await?;

    Ok(Ok(()))
}

/// Names the signs of the quick bar, in their order, and may name the order of all the signs
/// offered. Only how they are shown changes, so a published version takes it too, and the
/// same lists again change nothing.
pub async fn arrange(set: &ReactionSet, quick: &[String], order: &[String]) -> Done<()> {
    let held = items(set.id).await?;
    let offered = |keys: &[String]| {
        let distinct: HashSet<&String> = keys.iter().collect();

        distinct.len() == keys.len()
            && keys
                .iter()
                .all(|key| held.iter().any(|item| &item.key == key && item.retired_at.is_none()))
    };
    if quick.len() > MAX_QUICK || !offered(quick) || !offered(order) {
        return Ok(Err(Refused::Quick));
    }
    db::transaction(async |_| {
        for mut item in items(set.id).await? {
            let place = quick.iter().position(|key| *key == item.key).map(|at| at as i64);
            let position = order
                .iter()
                .position(|key| *key == item.key)
                .map_or(item.position, |at| at as i64 + 1);
            if item.quick_position != place || item.position != position {
                update!(item {
                    quick_position: place,
                    position: position,
                })
                .await?;
            }
        }

        Ok(())
    })
    .await?;
    changed().await?;

    Ok(Ok(()))
}

pub async fn publish(set: &mut ReactionSet) -> Done<()> {
    if set.published_at.is_some() {
        return Ok(Ok(()));
    }
    let active: Vec<ReactionItem> = items(set.id)
        .await?
        .into_iter()
        .filter(|item| item.retired_at.is_none())
        .collect();
    if active.len() < 2 {
        return Ok(Err(Refused::TooFew));
    }
    if !active
        .iter()
        .any(|item| set.neutral_key.as_deref() == Some(item.key.as_str()))
    {
        return Ok(Err(Refused::Neutral));
    }
    update!(set {
        published_at: Some(laravel::now().timestamp())
    })
    .await?;
    changed().await?;

    Ok(Ok(()))
}

/// The next version of a published set, to be changed and published in its turn. Asked again
/// while one is being made, answers with that one.
pub async fn new_version(editor: u64, set: &ReactionSet) -> Done<u64> {
    if set.published_at.is_none() {
        return Ok(Err(Refused::NotPublished));
    }
    let made = db::transaction(async |_| {
        let held = versions(&set.key).await?;
        if let Some(draft) = held.iter().find(|version| version.published_at.is_none()) {
            return Ok(draft.id);
        }
        let next = held.first().map_or(1, |latest| latest.version + 1);
        let copy = create!(ReactionSet {
            key: set.key.clone(),
            version: next,
            name: set.name.clone(),
            section: set.section.clone(),
            post_types: set.post_types.clone(),
            allows_multiple: set.allows_multiple,
            neutral_key: set.neutral_key.clone(),
            closed_at: held.iter().find_map(|version| version.closed_at),
            created_by: Some(editor),
        })
        .await?;
        for item in items(set.id)
            .await?
            .into_iter()
            .filter(|item| item.retired_at.is_none())
        {
            create!(ReactionItem {
                set_id: copy.id,
                key: item.key,
                label: item.label,
                image_path: item.image_path,
                image_hash: item.image_hash,
                warnings: item.warnings,
                position: item.position,
                quick_position: item.quick_position,
            })
            .await?;
        }

        Ok(copy.id)
    })
    .await?;
    changed().await?;

    Ok(Ok(made))
}

/// No sign is added to any version of the set from now on.
pub async fn close(set: &ReactionSet) -> laravel::Result<()> {
    for mut version in versions(&set.key).await? {
        if version.closed_at.is_none() {
            update!(version {
                closed_at: Some(laravel::now().timestamp())
            })
            .await?;
        }
    }

    changed().await
}

fn start_of(day: Date) -> laravel::Result<Timestamp> {
    Ok(TimeZone::UTC
        .to_timestamp(day.at(0, 0, 0, 0))
        .map_err(std::io::Error::other)?)
}

/// Gives a published set to posts of one kind in its topic. Without days, posts published
/// from now on keep it. With both, every such post offers it from the first day to the last,
/// days counted in UTC.
pub async fn assign(editor: u64, set: &ReactionSet, post_type: &str, days: Option<(Date, Date)>) -> Done<()> {
    if set.published_at.is_none() {
        return Ok(Err(Refused::NotPublished));
    }
    if !set.post_types.split(',').any(|allowed| allowed == post_type) {
        return Ok(Err(Refused::Kind));
    }
    let now = laravel::now().timestamp();
    let (starts, ends) = match days {
        Some((from, until)) => {
            let starts = start_of(from)?;
            let ends = start_of(until)? + 24.hours();
            if until < from || ends <= now {
                return Ok(Err(Refused::Window));
            }
            (starts, Some(ends))
        }
        None => (now, None),
    };
    let same: Vec<ReactionSetAssignment> = ReactionSetAssignment::query()
        .filter(ReactionSetAssignment::post_type.eq(post_type.to_owned()))
        .filter(ReactionSetAssignment::section.eq(set.section.clone()))
        .order_by(ReactionSetAssignment::id.desc())
        .get()
        .await?
        .into_iter()
        .collect();
    let repeated = match ends {
        Some(ends) => same
            .iter()
            .any(|row| row.set_id == set.id && row.starts_at == starts && row.ends_at == Some(ends)),
        // The set that is the lasting one already is not given again.
        None => same
            .iter()
            .find(|row| row.ends_at.is_none())
            .is_some_and(|row| row.set_id == set.id),
    };
    if !repeated {
        create!(ReactionSetAssignment {
            set_id: set.id,
            section: set.section.clone(),
            post_type: post_type.to_owned(),
            starts_at: starts,
            ends_at: ends,
            created_by: Some(editor),
        })
        .await?;
        changed().await?;
    }

    Ok(Ok(()))
}

/// The assignments of every version of a set, the newest first.
pub async fn assignments(key: &str) -> laravel::Result<Vec<ReactionSetAssignment>> {
    let ids: Vec<u64> = versions(key).await?.iter().map(|set| set.id).collect();

    Ok(ReactionSetAssignment::query()
        .filter(ReactionSetAssignment::set_id.is_in(ids))
        .order_by(ReactionSetAssignment::id.desc())
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Ends an assignment. Posts keep the set they were published with.
pub async fn unassign(set: &ReactionSet, assignment: u64) -> laravel::Result<()> {
    let ids: Vec<u64> = versions(&set.key).await?.iter().map(|set| set.id).collect();
    ReactionSetAssignment::query()
        .filter(ReactionSetAssignment::id.eq(assignment))
        .filter(ReactionSetAssignment::set_id.is_in(ids))
        .delete()
        .await?;

    changed().await
}

/// The posts still on an earlier version of the set that `viewer` may read, the newest first,
/// and how many there are.
pub async fn on_older(viewer: u64, set: &ReactionSet) -> laravel::Result<(Vec<(Post, i64)>, u64)> {
    let older: Vec<ReactionSet> = versions(&set.key)
        .await?
        .into_iter()
        .filter(|other| other.version < set.version)
        .collect();
    if older.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let pinned: Vec<PostReactionSet> = PostReactionSet::query()
        .filter(PostReactionSet::set_id.is_in(older.iter().map(|set| set.id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .collect();
    let apart: Vec<u64> = blocked_with(viewer).await?.into_iter().collect();
    let readable = || {
        Post::query()
            .filter(Post::id.is_in(pinned.iter().map(|row| row.post_id).collect::<Vec<_>>()))
            .filter(audience::readable_by(Some(viewer)) & col("posts.stage").is_in(["published", "archived"]))
            .filter(col("posts.author_id").is_not_in(apart.clone()))
    };
    let total = readable().count().await?;
    let posts = readable()
        .order_by(Post::id.desc())
        .limit(OLD_SHOWN)
        .get()
        .await?
        .into_iter()
        .map(|post| {
            let version = pinned
                .iter()
                .find(|row| row.post_id == post.id)
                .and_then(|row| older.iter().find(|set| set.id == row.set_id))
                .map_or(0, |set| set.version);

            (post, version)
        })
        .collect();

    Ok((posts, total))
}

/// The kinds a set may be given to, as it keeps them.
pub fn kinds(set: &ReactionSet) -> Vec<String> {
    set.post_types.split(',').map(str::to_owned).collect()
}

/// The name of the kind of a post, for the list of those on older versions.
pub fn kind_of(post: &Post) -> &'static str {
    kind(post.format)
}
