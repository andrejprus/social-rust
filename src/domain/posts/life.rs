//! A post after it is published: corrections and their history, the pins of a profile, the
//! archive, deletion with its way back, and the wall readers see.

use std::collections::BTreeMap;

use laravel::db::{self, Condition, col};
use laravel::model::update;
use laravel::pagination::Paginator;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::audience::{self, Reach};
use super::coauthors;
use super::content::{self, Block, ContentError, PictureFile};
use super::mentions;
use super::polls;
use super::revisions::{self, About};
use super::share;
use super::view::{self, View, ViewBlock};
use super::{LANGUAGES, advance, list::excerpt, owned, owned_or_deleted, write};
use crate::config::posts::PostsConfig;
use crate::domain::notifications::{self, About as Told, Event, Kind};
use crate::domain::privacy::{self, decide};
use crate::domain::{accounts, comments, media, onboarding, reactions};
use crate::events::{CoauthoredPostWithdrawn, PostChanged, PostWithdrawn};
use crate::models::{
    EditKind, MediaAsset, Post, PostAttachment, PostAudienceChange, PostLinkCard, PostRevision, PostStage, PostTopic,
    RevisionKind, User,
};

pub const MAX_NOTE: usize = 300;
/// How long a pin may be set for, in days; nought is until it is taken off.
pub const PIN_DAYS: [i64; 4] = [0, 1, 7, 30];
const WALL_PAGE: u64 = 10;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// A correction of a published post.
#[derive(Clone, Debug, Default)]
pub struct Correction {
    pub version: i64,
    pub blocks: Vec<Block>,
    pub language: String,
    pub topics: Vec<String>,
    pub note: String,
    pub major: bool,
    pub history_public: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Corrected {
    Done,
    NotFound,
    Stale,
    Content(ContentError),
    /// A picture that is not on the post already.
    Media,
    UnknownTopic,
    /// Somebody voted on a poll the correction would change.
    Voted,
}

/// Corrects a published post. Its address, date and readers stay as they are.
pub async fn edit(author: u64, public_id: &str, correction: Correction) -> laravel::Result<Corrected> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id)
            .await?
            .filter(|post| post.stage == PostStage::Published)
        else {
            return Ok(Corrected::NotFound);
        };
        if post.version != correction.version {
            return Ok(Corrected::Stale);
        }
        let config = laravel::config();
        let limits = config.section::<PostsConfig>();
        let mut blocks = content::normalize(correction.blocks.clone());
        if let Err(error) = content::check_publishable(&blocks, limits.max_chars, limits.max_images) {
            return Ok(Corrected::Content(error));
        }
        content::merge_duplicates(&mut blocks);
        if polls::locked(post.id, &revisions::blocks_of(&post).await?, &blocks).await? {
            return Ok(Corrected::Voted);
        }
        let attached: Vec<u64> = PostAttachment::query()
            .filter(PostAttachment::post_id.eq(post.id))
            .get()
            .await?
            .iter()
            .map(|row| row.media_asset_id)
            .collect();
        if content::media_of(&blocks).iter().any(|id| !attached.contains(id))
            || !write::pictures_usable(author, &blocks).await?
        {
            return Ok(Corrected::Media);
        }
        let mut topics = correction.topics.clone();
        topics.sort();
        topics.dedup();
        let offered = onboarding::offered_interests();
        if topics.iter().any(|topic| !offered.contains(topic)) {
            return Ok(Corrected::UnknownTopic);
        }
        let language = if LANGUAGES.contains(&correction.language.as_str()) {
            correction.language.clone()
        } else {
            post.language.clone()
        };
        let labelled: Vec<String> = PostTopic::query()
            .filter(PostTopic::post_id.eq(post.id))
            .order_by(PostTopic::topic)
            .get()
            .await?
            .iter()
            .map(|row| row.topic.clone())
            .collect();
        let changed = blocks != revisions::blocks_of(&post).await? || topics != labelled || language != post.language;
        if !advance(&mut post, correction.version).await? {
            return Ok(Corrected::Stale);
        }
        update!(post {
            history_public: correction.history_public
        })
        .await?;
        if !changed {
            return Ok(Corrected::Done);
        }
        let note = Some(correction.note.trim().to_owned()).filter(|note| !note.is_empty());
        let kind = if correction.major {
            EditKind::Major
        } else {
            EditKind::Minor
        };
        let about = About {
            note: note.clone(),
            edit_kind: Some(kind),
            ..About::default()
        };
        // Co-authors approved the words as they were.
        if blocks != revisions::blocks_of(&post).await? {
            coauthors::reopen(post.id).await?;
        }
        revisions::append(&mut post, author, &blocks, RevisionKind::Edited, about).await?;
        write::attach(post.id, &blocks).await?;
        write::label(post.id, &topics).await?;
        update!(post {
            language: language,
            plain_text: content::plain_text(&blocks),
            format: content::format(&blocks),
            edited_at: Some(now()),
            edit_note: note,
        })
        .await?;
        polls::sync(&post, &blocks).await?;
        super::cards::sync(&post, &blocks).await?;
        let added = mentions::sync(&post, &blocks).await?;
        // A publication that can still be taken back tells everybody when that time is over.
        if post.announce_at.is_none_or(|until| until <= now()) {
            mentions::signal(&post, Some(&added)).await?;
        }
        PostChanged {
            post_id: post.id,
            edit_kind: kind.as_str(),
        }
        .dispatch()
        .await?;

        Ok(Corrected::Done)
    })
    .await
}

/// One published state of a post.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub number: i64,
    pub blocks: Vec<ViewBlock>,
    pub edit_kind: Option<String>,
    pub note: Option<String>,
    pub at: Timestamp,
    pub current: bool,
}

/// The published states of a post, newest first; `None` for whoever may not see them.
///
/// Readers see the history only where the author opened it, and nothing from before the last
/// change of who may read: what was written for other readers stays with the author.
pub async fn history(post: &Post, viewer: Option<u64>) -> laravel::Result<Option<Vec<Version>>> {
    let own = viewer == Some(post.author_id);
    if post.stage == PostStage::Trashed || (!own && !(post.history_public && audience::can_read(post, viewer).await?)) {
        return Ok(None);
    }
    let mut versions = Vec::new();
    for revision in &states(post, own).await? {
        let current = post.current_revision_id == Some(revision.id);
        versions.push(Version {
            number: revision.number,
            blocks: mentions::project(post, viewer, false, as_it_stood(post, revision).await?).await?,
            edit_kind: revision.edit_kind.clone(),
            note: revision.note.clone(),
            at: revision.created_at,
            current,
        });
    }

    Ok(Some(versions))
}

/// The stored versions behind [`history`], newest first: all of them for the author.
async fn states(post: &Post, own: bool) -> laravel::Result<Vec<PostRevision>> {
    let changed = PostAudienceChange::query()
        .filter(PostAudienceChange::post_id.eq(post.id))
        .order_by(PostAudienceChange::id.desc())
        .first()
        .await?
        .map(|change| change.created_at);
    let revisions = PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .filter(col("post_revisions.kind").eq("published") | col("post_revisions.kind").eq("edited"))
        .order_by(PostRevision::number.desc())
        .get()
        .await?;

    Ok(revisions
        .into_iter()
        .filter(|revision| {
            own || post.current_revision_id == Some(revision.id)
                || changed.is_none_or(|changed| revision.created_at > changed)
        })
        .collect())
}

/// The words of every version the history shows `viewer`, who may already read the post and
/// did not write it.
pub(crate) async fn past_words(post: &Post, viewer: u64) -> laravel::Result<Vec<String>> {
    let mut words = Vec::new();
    if post.history_public {
        for revision in &states(post, false).await? {
            let blocks = mentions::project(post, Some(viewer), false, revisions::parse(revision)).await?;
            words.push(content::plain_text(&blocks));
        }
    }

    Ok(words)
}

/// A picture as one version of the post had it, to whoever may see that version.
pub async fn history_picture(
    post: &Post,
    viewer: Option<u64>,
    number: i64,
    asset: u64,
) -> laravel::Result<Option<MediaAsset>> {
    let named = history(post, viewer)
        .await?
        .unwrap_or_default()
        .iter()
        .find(|version| version.number == number)
        .is_some_and(|version| content::media_of(&version.blocks).contains(&asset));
    if !named {
        return Ok(None);
    }

    MediaAsset::find(asset).await
}

/// The blocks of one stored version with the pictures it named, also those a later
/// correction took out. Each is addressed through that version, which checks the reader anew.
async fn as_it_stood(post: &Post, revision: &PostRevision) -> laravel::Result<Vec<ViewBlock>> {
    let blocks = revisions::parse(revision);
    let mut pictures = Vec::new();
    for media in content::media_of(&blocks) {
        let Some(asset) = MediaAsset::find(media)
            .await?
            .filter(|asset| asset.owner_id == post.author_id)
        else {
            continue;
        };
        pictures.push(Block::Image {
            key: String::new(),
            media,
            alt: String::new(),
            caption: None,
            full_width: false,
            file: Some(PictureFile {
                url: format!("/posts/{}/history/{}/media/{media}", post.public_id, revision.number),
                width: asset.width,
                height: asset.height,
            }),
        });
    }

    Ok(view::shown(blocks, pictures))
}

/// Why a post that once could be read is not there now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    Archived,
    Deleted,
    Ended,
}

impl Gone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Archived => "archived",
            Self::Deleted => "deleted",
            Self::Ended => "ended",
        }
    }
}

/// What to tell `viewer` about a post they cannot open: only somebody its audience would let
/// in learns that it was put away or deleted, and nothing else. For everybody else, and for a
/// post that was never published, this is `None`: the address answers as one never used.
pub async fn gone(post: &Post, viewer: Option<u64>) -> laravel::Result<Option<Gone>> {
    let why = match post.stage {
        PostStage::Archived => Gone::Archived,
        PostStage::Trashed => Gone::Deleted,
        PostStage::Published if super::expiry::ended(post) => Gone::Ended,
        _ => return Ok(None),
    };
    if post.published_at.is_none() {
        return Ok(None);
    }
    if viewer == Some(post.author_id) {
        return Ok(Some(why));
    }
    let visible = User::find(post.author_id)
        .await?
        .is_some_and(|author| accounts::is_visible(&author));
    if !visible {
        return Ok(None);
    }
    let relation = privacy::relation(post.author_id, viewer).await?;

    Ok(decide(&audience::rule(post).await?, &relation).allowed.then_some(why))
}

/// Posts whose pin still holds.
fn pinned_now() -> Condition {
    col("posts.pinned_at").is_not_null() & (col("posts.pinned_until").is_null() | col("posts.pinned_until").gt(now()))
}

pub fn is_pinned(post: &Post) -> bool {
    post.pinned_at.is_some() && post.pinned_until.is_none_or(|until| until > now())
}

async fn pins(author: u64) -> laravel::Result<Vec<Post>> {
    Ok(Post::query()
        .filter(Post::author_id.eq(author))
        .filter(col("posts.stage").eq("published") & pinned_now())
        .order_by(Post::pin_position)
        .order_by(Post::id.desc())
        .get()
        .await?
        .into_iter()
        .collect())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    pub id: String,
    pub excerpt: String,
    pub until: Option<Timestamp>,
}

pub async fn pinned(author: u64) -> laravel::Result<Vec<Pin>> {
    Ok(pins(author)
        .await?
        .into_iter()
        .map(|post| Pin {
            excerpt: excerpt(&post.plain_text),
            until: post.pinned_until,
            id: post.public_id,
        })
        .collect())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Pinned {
    Done,
    NotFound,
    BadDuration,
    /// Every place is taken: one of them has to be named to give way.
    Full,
}

async fn unpin_post(post: &mut Post) -> laravel::Result<()> {
    update!(post {
        pinned_at: None::<Timestamp>,
        pinned_until: None::<Timestamp>,
        pin_position: None::<i64>,
    })
    .await?;

    Ok(())
}

/// Pins a published post on top of its author's wall, or changes how long it stays there.
pub async fn pin(author: u64, public_id: &str, days: i64, replace: Option<&str>) -> laravel::Result<Pinned> {
    if !PIN_DAYS.contains(&days) {
        return Ok(Pinned::BadDuration);
    }
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id)
            .await?
            .filter(|post| post.stage == PostStage::Published)
        else {
            return Ok(Pinned::NotFound);
        };
        let until = (days > 0).then(|| now() + (days * 24).hours());
        if is_pinned(&post) {
            update!(post { pinned_until: until }).await?;
            return Ok(Pinned::Done);
        }
        let mut held = pins(author).await?;
        let limit = laravel::config().section::<PostsConfig>().max_pins;
        // A new pin goes on top; one that replaces another takes its place.
        let mut position = held
            .iter()
            .filter_map(|post| post.pin_position)
            .min()
            .map_or(0, |first| first - 1);
        if held.len() as u64 >= limit {
            let Some(at) = held.iter().position(|post| Some(post.public_id.as_str()) == replace) else {
                return Ok(Pinned::Full);
            };
            let mut old = held.swap_remove(at);
            position = old.pin_position.unwrap_or(position);
            unpin_post(&mut old).await?;
        }
        update!(post {
            pinned_at: Some(now()),
            pinned_until: until,
            pin_position: Some(position),
        })
        .await?;

        Ok(Pinned::Done)
    })
    .await
}

/// Returns a post to its place in time. `false` if there is no such post.
pub async fn unpin(author: u64, public_id: &str) -> laravel::Result<bool> {
    let Some(mut post) = owned(author, public_id).await? else {
        return Ok(false);
    };
    unpin_post(&mut post).await?;

    Ok(true)
}

/// Moves a pin one place up or down among the others.
pub async fn move_pin(author: u64, public_id: &str, up: bool) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let mut held = pins(author).await?;
        let Some(at) = held.iter().position(|post| post.public_id == public_id) else {
            return Ok(false);
        };
        let to = if up {
            at.saturating_sub(1)
        } else {
            (at + 1).min(held.len() - 1)
        };
        held.swap(at, to);
        for (position, mut post) in (0_i64..).zip(held) {
            update!(post {
                pin_position: Some(position)
            })
            .await?;
        }

        Ok(true)
    })
    .await
}

/// Tells that a post stopped being shown, and its co-authors with it.
pub(crate) async fn withdrawn(post: u64) -> laravel::Result<()> {
    PostWithdrawn { post_id: post }.dispatch().await?;
    // Before the co-authors are told, or their new notice would be cancelled with the rest.
    notifications::source_removed(Told::Post(post)).await?;
    let user_ids = coauthors::ids(post).await?;
    if !user_ids.is_empty() {
        if let Some(gone) = Post::find(post).await? {
            for user in &user_ids {
                let key = format!("coauthor_withdrawn:{post}:{}", gone.version);
                let event = Event::new(*user, Kind::CoauthorWithdrawn, key, Told::Post(post))
                    .by(gone.author_id)
                    .on_post(post);
                notifications::record(event).await?;
            }
        }
        CoauthoredPostWithdrawn {
            post_id: post,
            user_ids,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// Who could read the post as it stands, to notice later that this changed.
async fn readers_mark(post: &Post) -> laravel::Result<String> {
    let choice = audience::stored(post).await?;
    let media = content::media_of(&revisions::blocks_of(post).await?);

    audience::fingerprint(post.author_id, &choice, &media).await
}

/// Takes a published post off view and keeps it. `false` if there is none.
pub async fn archive(author: u64, public_id: &str) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await? else {
            return Ok(false);
        };
        if post.stage == PostStage::Archived {
            return Ok(true);
        }
        if post.stage != PostStage::Published {
            return Ok(false);
        }
        let mark = readers_mark(&post).await?;
        unpin_post(&mut post).await?;
        let next = post.version + 1;
        update!(post {
            stage: PostStage::Archived,
            version: next,
            archived_at: Some(now()),
            set_aside_audience: Some(mark),
        })
        .await?;
        audience::revoke_links(post.id).await?;
        withdrawn(post.id).await?;

        Ok(true)
    })
    .await
}

#[derive(Debug, PartialEq, Eq)]
pub enum Back {
    Done,
    NotFound,
    /// Those who could read it are not the same any more; the author has to agree.
    Confirm(Reach),
}

/// Whether the readers differ from those the post had when it was put aside.
async fn moved(post: &Post) -> laravel::Result<Option<Reach>> {
    if post.set_aside_audience.as_deref() == Some(readers_mark(post).await?.as_str()) {
        return Ok(None);
    }
    let rule = audience::rule(post).await?;

    Ok(Some(audience::reach(post.author_id, &rule).await?))
}

async fn shown_again(post: &Post) -> laravel::Result<()> {
    PostChanged {
        post_id: post.id,
        edit_kind: EditKind::Minor.as_str(),
    }
    .dispatch()
    .await
}

pub async fn unarchive(author: u64, public_id: &str, confirmed: bool) -> laravel::Result<Back> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await? else {
            return Ok(Back::NotFound);
        };
        if post.stage == PostStage::Published {
            return Ok(Back::Done);
        }
        if post.stage != PostStage::Archived {
            return Ok(Back::NotFound);
        }
        if !confirmed && let Some(reach) = moved(&post).await? {
            return Ok(Back::Confirm(reach));
        }
        let next = post.version + 1;
        update!(post {
            stage: PostStage::Published,
            version: next,
            archived_at: None::<Timestamp>,
            set_aside_audience: None::<String>,
        })
        .await?;
        shown_again(&post).await?;

        Ok(Back::Done)
    })
    .await
}

/// The stage a deleted post came from. Anything unknown comes back as a draft, seen by
/// nobody else.
fn stage_named(name: Option<&str>) -> PostStage {
    name.and_then(PostStage::parse)
        // A time set before the deletion is not kept: it may be long past.
        .filter(|stage| !matches!(stage, PostStage::Trashed | PostStage::Scheduled))
        .unwrap_or(PostStage::Draft)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thrown {
    /// Kept until it is purged.
    Trashed,
    /// It held nothing, so nothing was kept.
    Deleted,
    NotFound,
}

pub async fn trash(author: u64, public_id: &str) -> laravel::Result<Thrown> {
    db::transaction(async |_| {
        let Some(mut post) = owned_or_deleted(author, public_id).await? else {
            return Ok(Thrown::NotFound);
        };
        if post.stage == PostStage::Trashed {
            return Ok(Thrown::Trashed);
        }
        let empty = matches!(post.stage, PostStage::Draft | PostStage::Shelved)
            && post.plain_text.is_empty()
            && !PostAttachment::query()
                .filter(PostAttachment::post_id.eq(post.id))
                .exists()
                .await?
            && !PostRevision::query()
                .filter(PostRevision::post_id.eq(post.id))
                .filter(col("post_revisions.kind").eq("checkpoint"))
                .exists()
                .await?;
        if empty {
            post.delete().await?;
            return Ok(Thrown::Deleted);
        }
        let from = post.stage;
        let mark = match from {
            PostStage::Published => Some(readers_mark(&post).await?),
            _ => post.set_aside_audience.clone(),
        };
        unpin_post(&mut post).await?;
        let next = post.version + 1;
        let days = laravel::config().section::<PostsConfig>().trash_days.max(0);
        update!(post {
            stage: PostStage::Trashed,
            version: next,
            trashed_at: Some(now()),
            trashed_from: Some(from.as_str().to_owned()),
            scheduled_at: None::<Timestamp>,
            scheduled_zone: None::<String>,
            schedule_problem: None::<String>,
            purge_after: Some(now() + (days * 24).hours()),
            set_aside_audience: mark,
        })
        .await?;
        audience::revoke_links(post.id).await?;
        if from == PostStage::Published {
            withdrawn(post.id).await?;
        }

        Ok(Thrown::Trashed)
    })
    .await
}

/// Undoes a deletion that was not purged yet.
pub async fn restore(author: u64, public_id: &str, confirmed: bool) -> laravel::Result<Back> {
    db::transaction(async |_| {
        let Some(mut post) = owned_or_deleted(author, public_id).await? else {
            return Ok(Back::NotFound);
        };
        if post.stage != PostStage::Trashed {
            return Ok(Back::Done);
        }
        let back = stage_named(post.trashed_from.as_deref());
        if back == PostStage::Published
            && !confirmed
            && let Some(reach) = moved(&post).await?
        {
            return Ok(Back::Confirm(reach));
        }
        let next = post.version + 1;
        let mark = (back == PostStage::Archived)
            .then(|| post.set_aside_audience.clone())
            .flatten();
        update!(post {
            stage: back,
            version: next,
            trashed_at: None::<Timestamp>,
            trashed_from: None::<String>,
            purge_after: None::<Timestamp>,
            set_aside_audience: mark,
        })
        .await?;
        if back == PostStage::Published {
            shown_again(&post).await?;
        }

        Ok(Back::Done)
    })
    .await
}

/// Removes a deleted post for good and returns the files that nothing else shows.
async fn erase(post: Post) -> laravel::Result<Vec<String>> {
    let author = post.author_id;
    let mut pictures: Vec<u64> = PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post.id))
        .get()
        .await?
        .iter()
        .map(|row| row.media_asset_id)
        .collect();
    for revision in PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .get()
        .await?
        .iter()
    {
        pictures.extend(content::media_of(&revisions::parse(revision)));
    }
    let cover = PostLinkCard::first_where(PostLinkCard::post_id.eq(post.id))
        .await?
        .and_then(|row| row.cover_path.clone());
    let replies = comments::write::pictures_under(post.id).await?;
    reactions::forget_post(post.id).await?;
    post.delete().await?;

    let mut files = revisions::release(author, pictures).await?;
    files.extend(replies);
    // A branch of the post may show the same cover.
    if let Some(path) = cover {
        let used = PostLinkCard::query()
            .filter(col("post_link_cards.cover_path").eq(path.as_str()))
            .exists()
            .await?;
        if !used {
            files.push(path);
        }
    }

    Ok(files)
}

/// Ends a deleted post at its author's request. `false` if there is none.
pub async fn purge(author: u64, public_id: &str) -> laravel::Result<bool> {
    let files = db::transaction(async |_| match owned_or_deleted(author, public_id).await? {
        Some(post) if post.stage == PostStage::Trashed => Ok(Some(erase(post).await?)),
        _ => Ok(None),
    })
    .await?;
    let Some(files) = files else {
        return Ok(false);
    };
    media::delete_files(files).await?;

    Ok(true)
}

/// Deletes pictures taken out of a post a day ago or more, which nothing shows any more. A
/// draft saved over its own text leaves no other trace of them. A picture that lost its post
/// some other way starts its day now.
async fn sweep_pictures() -> laravel::Result<()> {
    let attached = || col("media_assets.id").is_in(db::table("post_attachments").select(["media_asset_id"]));
    let unmarked = MediaAsset::query()
        .filter(col("media_assets.loose_since").is_null())
        .filter(!attached())
        .get()
        .await?;
    let unmarked: Vec<u64> = unmarked.iter().map(|asset| asset.id).collect();
    media::mark_loose(&unmarked, Some(now())).await?;

    let loose = MediaAsset::query()
        .filter(col("media_assets.loose_since").lt(now() - 24.hours()))
        .filter(!attached())
        .get()
        .await?;
    let mut owners: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for asset in loose.iter() {
        owners.entry(asset.owner_id).or_default().push(asset.id);
    }
    for (owner, assets) in owners {
        let files = db::transaction(async |_| revisions::release(owner, assets.clone()).await).await?;
        media::delete_files(files).await?;
    }

    Ok(())
}

/// Purges what was deleted long enough ago and takes off pins whose time is over.
pub async fn maintain() -> laravel::Result<u64> {
    let due = Post::query()
        .filter(col("posts.stage").eq("trashed") & col("posts.purge_after").le(now()))
        .order_by(Post::id)
        .limit(500)
        .get()
        .await?;
    let mut purged = 0;
    for post in due.into_iter() {
        if purge(post.author_id, &post.public_id).await? {
            purged += 1;
        }
    }
    sweep_pictures().await?;
    super::cards::sweep().await?;
    let expired = Post::query()
        .filter(col("posts.pinned_until").le(now()))
        .limit(500)
        .get()
        .await?;
    for mut post in expired.into_iter() {
        unpin_post(&mut post).await?;
    }

    Ok(purged)
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub post: View,
    pub pinned: bool,
}

/// The published posts of one person as `viewer` may read them.
#[derive(Debug, Serialize)]
pub struct Wall {
    pub items: Vec<Entry>,
    /// How many this reader can see, pinned ones included.
    pub total: u64,
    pub previous: Option<String>,
    pub next: Option<String>,
    /// Something listed is not for signed-out visitors, so the page may not be kept.
    #[serde(skip)]
    pub private: bool,
    /// Something listed was not offered to search engines by its author.
    #[serde(skip)]
    pub unlisted: bool,
}

/// Pinned posts first, then the rest in order of publication. Only what the reader may read
/// is counted or listed.
pub async fn wall(owner: u64, viewer: Option<u64>, first_page: bool) -> laravel::Result<Wall> {
    let readable =
        || col("posts.author_id").eq(owner) & col("posts.stage").eq("published") & audience::readable_by(viewer);
    let total = Post::query().filter(readable()).count().await?;
    let mut posts: Vec<(Post, bool)> = Vec::new();
    if first_page {
        let held = Post::query()
            .filter(readable() & pinned_now())
            .order_by(Post::pin_position)
            .order_by(Post::id.desc())
            .get()
            .await?;
        posts.extend(held.into_iter().map(|post| (post, true)));
    }
    let rows: Paginator<Post> = Post::query()
        .filter(readable() & !pinned_now())
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .paginate(WALL_PAGE)
        .await?
        .with_query_string();
    let (previous, next) = (rows.previous_page_url(), rows.next_page_url());
    posts.extend(rows.into_items().into_iter().map(|post| (post, false)));
    let mut items = Vec::new();
    let (mut private, mut unlisted) = (false, false);
    for (post, pinned) in posts {
        private |= !audience::can_read(&post, None).await?;
        unlisted |= !share::indexable(&post).await?;
        if let Some(post) = view::view(&post, viewer, None).await? {
            items.push(Entry { post, pinned });
        }
    }

    Ok(Wall {
        items,
        total,
        previous,
        next,
        private,
        unlisted,
    })
}
