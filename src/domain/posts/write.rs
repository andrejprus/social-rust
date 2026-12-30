//! Writing a post: drafts, publication, taking it back and its pictures.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use super::audience::{self, Choice, ChoiceError, Reach};
use super::blocks;
use super::content::{self, Block, ContentError};
use super::jobs::AnnouncePost;
use super::mentions;
use super::polls;
use super::revisions::{self, About};
use super::{LANGUAGES, advance, drafts, list, owned};
use crate::config::posts::PostsConfig;
use crate::domain::{media, onboarding};
use crate::models::{MediaAsset, MediaStatus, Post, PostAttachment, PostRevision, PostStage, PostTopic, RevisionKind};

/// Now, no finer than the database keeps it: the queued announcement compares the two.
fn now() -> Timestamp {
    let now = laravel::now().timestamp();

    Timestamp::from_microsecond(now.as_microsecond()).unwrap_or(now)
}

/// What a composer sends.
#[derive(Clone, Debug, Default)]
pub struct Submission {
    pub blocks: Vec<Block>,
    pub choice: Choice,
    /// Readers of the chosen circles stay as they are today.
    pub keep_members: bool,
    pub language: String,
    pub topics: Vec<String>,
    pub publish: bool,
    /// The author agreed that more people than usual will read it.
    pub confirmed: bool,
    /// From the preview the author looked at; publishing stops if the answer changed since.
    pub fingerprint: Option<String>,
    /// The text as it was before a large paste or a clearing, to keep as a checkpoint.
    pub before: Option<Vec<Block>>,
}

/// Where a submission goes.
#[derive(Clone, Debug)]
pub enum Target {
    /// The composer's own key: sent twice, it is the same post.
    New(String),
    /// An existing draft at the version the composer last saw.
    Existing(String, i64),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Saved {
    Done {
        public_id: String,
        published: bool,
        version: i64,
    },
    NotFound,
    /// Saved from somewhere else meanwhile.
    Stale,
    /// A published post is not a draft.
    Published,
    /// Waiting for its time: taken off the schedule before it is written on.
    Scheduled,
    /// A co-author has not approved this text.
    AwaitingCoauthors,
    /// The end set for the post has passed.
    Ended,
    Content(ContentError),
    Audience(ChoiceError),
    UnknownTopic,
    /// A picture that is not the author's or not ready.
    Media,
    /// Wider than the author's default, and not yet agreed to.
    Widens(Reach),
    /// The readers or pictures changed since the preview.
    Changed,
}

/// The pictures of the blocks, all the author's own and ready.
pub(crate) async fn pictures_usable(author: u64, blocks: &[Block]) -> laravel::Result<bool> {
    for id in content::media_of(blocks) {
        let usable = MediaAsset::find(id)
            .await?
            .is_some_and(|asset| asset.owner_id == author && asset.status == MediaStatus::Ready);
        if !usable {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Makes the attachment rows mirror the picture blocks. A picture that is no longer used
/// keeps its file: a checkpoint may still name it, and it goes with the draft or account.
pub(crate) async fn attach(post: u64, blocks: &[Block]) -> laravel::Result<()> {
    let mut kept = Vec::new();
    let none = None;
    let pictures = content::walk(blocks).into_iter().flat_map(|block| match block {
        Block::Image {
            key,
            media,
            alt,
            caption,
            ..
        } => vec![(key, *media, alt, caption)],
        Block::Poll { poll, .. } => poll
            .options
            .iter()
            .filter_map(|option| Some((&option.key, option.media?, &option.alt, &none)))
            .collect(),
        _ => Vec::new(),
    });
    for (position, (key, media, alt, caption)) in (0_i64..).zip(pictures) {
        kept.push(media);
        let existing = PostAttachment::query()
            .filter(PostAttachment::post_id.eq(post) & PostAttachment::media_asset_id.eq(media))
            .first()
            .await?;
        match existing {
            Some(mut row) => {
                update!(row {
                    block_key: key.clone(),
                    position: position,
                    alt: alt.clone(),
                    caption: caption.clone(),
                })
                .await?;
            }
            None => {
                create!(PostAttachment {
                    post_id: post,
                    media_asset_id: media,
                    block_key: key.clone(),
                    position: position,
                    alt: alt.clone(),
                    caption: caption.clone(),
                })
                .await?;
            }
        }
    }
    let rows = PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post))
        .get()
        .await?;
    let mut dropped = Vec::new();
    for row in rows.into_iter() {
        if !kept.contains(&row.media_asset_id) {
            dropped.push(row.media_asset_id);
            row.delete().await?;
        }
    }
    media::mark_loose(&dropped, Some(now())).await?;
    media::mark_loose(&kept, None).await
}

pub(crate) async fn label(post: u64, topics: &[String]) -> laravel::Result<()> {
    PostTopic::query().filter(PostTopic::post_id.eq(post)).delete().await?;
    for topic in topics {
        create!(PostTopic {
            post_id: post,
            topic: topic.clone(),
        })
        .await?;
    }

    Ok(())
}

pub(crate) async fn new_post(author: u64, client_id: &str) -> laravel::Result<Post> {
    create!(Post {
        public_id: laravel::str::random(16),
        author_id: author,
        client_id: client_id,
        stage: PostStage::Draft,
        version: 1_i64,
        audience: "only_me",
        comment_audience: "only_me",
        language: "en",
        plain_text: "",
    })
    .await
}

/// Saves a draft and, if asked, publishes it, all or nothing. The revision, the pictures and
/// the audience are written together; the announcement is queued only once that is stored.
pub async fn save(author: u64, target: Target, submission: Submission) -> laravel::Result<Saved> {
    let attempt = db::transaction(async |_| write(author, &target, &submission).await).await;

    match attempt {
        // Two submissions of one composer at once: the second finds what the first made.
        Err(error) if db::is_unique_violation(&error) => {
            db::transaction(async |_| write(author, &target, &submission).await).await
        }
        other => other,
    }
}

async fn write(author: u64, target: &Target, submission: &Submission) -> laravel::Result<Saved> {
    let existing = match target {
        Target::New(client_id) => {
            Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(client_id.as_str())).await?
        }
        Target::Existing(public_id, _) => {
            let Some(post) = owned(author, public_id).await? else {
                return Ok(Saved::NotFound);
            };
            Some(post)
        }
    };
    if let Some(post) = &existing {
        match post.stage {
            PostStage::Published => {
                // The same submission again: it was published by the first.
                return Ok(match target {
                    Target::New(_) => Saved::Done {
                        public_id: post.public_id.clone(),
                        published: true,
                        version: post.version,
                    },
                    Target::Existing(..) => Saved::Published,
                });
            }
            PostStage::Archived | PostStage::Trashed => return Ok(Saved::NotFound),
            // Writing on it would quietly take it off the schedule.
            PostStage::Scheduled => return Ok(Saved::Scheduled),
            PostStage::Draft | PostStage::Shelved => {}
        }
        match target {
            Target::Existing(_, version) if *version != post.version => return Ok(Saved::Stale),
            // Sent again under the composer's key: it may not write over a later text. A post
            // made by an upload has none yet.
            Target::New(_)
                if post.current_revision_id.is_some()
                    && revisions::blocks_of(post).await? != content::normalize(submission.blocks.clone()) =>
            {
                return Ok(Saved::Stale);
            }
            _ => {}
        }
    }

    let config = laravel::config();
    let limits = config.section::<PostsConfig>();
    let mut blocks = content::normalize(submission.blocks.clone());
    let checked = if submission.publish {
        content::check_publishable(&blocks, limits.max_chars, limits.max_images)
    } else {
        content::check(&blocks, limits.max_chars, limits.max_images)
    };
    if let Err(error) = checked {
        return Ok(Saved::Content(error));
    }
    if !pictures_usable(author, &blocks).await? {
        return Ok(Saved::Media);
    }
    if submission.publish {
        content::merge_duplicates(&mut blocks);
    }
    let mut topics = submission.topics.clone();
    topics.sort();
    topics.dedup();
    let offered = onboarding::offered_interests();
    if topics.iter().any(|topic| !offered.contains(topic)) {
        return Ok(Saved::UnknownTopic);
    }
    let language = if LANGUAGES.contains(&submission.language.as_str()) {
        submission.language.clone()
    } else {
        "en".to_owned()
    };

    let mut choice = submission.choice.clone().tidied();
    let kept = match &existing {
        Some(post) => audience::stored(post).await?,
        None => audience::default_choice(author).await?,
    };
    if submission.keep_members
        && let Some(error) = audience::keep_today(author, &mut choice, &kept).await?
    {
        return Ok(Saved::Audience(error));
    }
    if let Some(error) = audience::check(author, &choice, &kept).await? {
        return Ok(Saved::Audience(error));
    }
    if submission.publish {
        if let Some(post) = &existing {
            if super::expiry::ended(post) {
                return Ok(Saved::Ended);
            }
            let mark = super::coauthors::mark(post.id, &blocks, &choice).await?;
            if super::coauthors::pending(post.id, &mark).await? {
                return Ok(Saved::AwaitingCoauthors);
            }
        }
        if let Some(seen) = &submission.fingerprint
            && *seen != audience::fingerprint(author, &choice, &content::media_of(&blocks)).await?
        {
            return Ok(Saved::Changed);
        }
        if !submission.confirmed {
            let limited = crate::domain::privacy::policy::settings(author)
                .await?
                .is_some_and(|settings| settings.limited_mode);
            let usual = audience::default_choice(author).await?.rule(limited);
            let chosen = choice.rule(limited);
            if audience::widens(author, &usual, &chosen).await? {
                return Ok(Saved::Widens(audience::reach(author, &chosen).await?));
            }
        }
    }

    let mut post = match existing {
        Some(mut post) => {
            let seen = post.version;
            if !advance(&mut post, seen).await? {
                return Ok(Saved::Stale);
            }
            post
        }
        None => match target {
            Target::New(client_id) => new_post(author, client_id).await?,
            Target::Existing(..) => return Ok(Saved::NotFound),
        },
    };
    if let Some(before) = &submission.before {
        let before = content::normalize(before.clone());
        if content::check(&before, usize::MAX, limits.max_images).is_ok() && pictures_usable(author, &before).await? {
            revisions::keep(&post, author, &before, None).await?;
        }
    }
    let kind = if submission.publish {
        RevisionKind::Published
    } else {
        RevisionKind::Draft
    };
    blocks::count_usage(author, &revisions::blocks_of(&post).await?, &blocks).await?;
    revisions::append(&mut post, author, &blocks, kind, About::default()).await?;
    attach(post.id, &blocks).await?;
    label(post.id, &topics).await?;
    audience::store(&mut post, &choice).await?;
    mentions::sync(&post, &blocks).await?;
    let readiness = drafts::readiness(&blocks, &topics, &choice);
    update!(post {
        // Writing on a shelved draft takes it up again.
        stage: PostStage::Draft,
        language: language,
        plain_text: content::plain_text(&blocks),
        format: content::format(&blocks),
        readiness: readiness,
    })
    .await?;
    if submission.publish {
        go_live(&mut post, &blocks, limits.undo_seconds).await?;
    }

    Ok(Saved::Done {
        public_id: post.public_id.clone(),
        published: submission.publish,
        version: post.version,
    })
}

/// Makes a checked post public. Its text, pictures and audience are already stored; call
/// inside the transaction that stored them. Others are told after `undo` seconds.
pub(crate) async fn go_live(post: &mut Post, blocks: &[Block], undo: i64) -> laravel::Result<()> {
    let published = now();
    let undo = undo.max(0);
    update!(post {
        stage: PostStage::Published,
        published_at: Some(published),
        announce_at: Some(published + undo.seconds()),
        scheduled_at: None::<Timestamp>,
        scheduled_zone: None::<String>,
        schedule_problem: None::<String>,
    })
    .await?;
    drafts::shelve_others(post).await?;
    mentions::recheck(post).await?;
    polls::sync(post, blocks).await?;
    crate::domain::reactions::offer::pin(post).await?;
    super::cards::sync(post, blocks).await?;
    AnnouncePost {
        post_id: post.id,
        published_at: published,
    }
    .dispatch()
    .delay(undo.seconds())
    .await?;

    Ok(())
}

/// Whether the author can still take the publication back.
pub fn can_undo(post: &Post) -> bool {
    post.stage == PostStage::Published && post.announce_at.is_some_and(|until| until > now())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    Done,
    NotFound,
    TooLate,
}

/// Takes a publication back into a draft before others were told of it.
pub async fn undo(author: u64, public_id: &str) -> laravel::Result<Undone> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await? else {
            return Ok(Undone::NotFound);
        };
        // Sent twice: it is a draft already.
        if post.stage == PostStage::Draft {
            return Ok(Undone::Done);
        }
        if !can_undo(&post) {
            return Ok(Undone::TooLate);
        }
        let next = post.version + 1;
        update!(post {
            stage: PostStage::Draft,
            version: next,
            published_at: None::<Timestamp>,
            announce_at: None::<Timestamp>,
            pinned_at: None::<Timestamp>,
            pinned_until: None::<Timestamp>,
            pin_position: None::<i64>,
            edited_at: None::<Timestamp>,
            edit_note: None::<String>,
        })
        .await?;
        // Votes cast in the meantime go with the publication they answered.
        polls::withdraw(post.id).await?;
        // Nothing of what was taken back may turn up in the history of a later publication.
        let out = PostRevision::query()
            .filter(PostRevision::post_id.eq(post.id))
            .filter(col("post_revisions.kind").eq("published") | col("post_revisions.kind").eq("edited"))
            .get()
            .await?;
        for mut revision in out.into_iter() {
            update!(revision {
                kind: RevisionKind::Draft
            })
            .await?;
        }
        audience::revoke_links(post.id).await?;
        super::life::withdrawn(post.id).await?;

        Ok(Undone::Done)
    })
    .await
}

/// The newest draft of the author that holds something, to carry on with.
pub async fn latest_draft(author: u64) -> laravel::Result<Option<Post>> {
    Post::query()
        .filter(Post::author_id.eq(author))
        .filter(col("posts.stage").eq("draft"))
        .filter(
            col("posts.plain_text").ne("")
                | col("posts.id").is_in(db::table("post_attachments").select(["post_id"]))
                | list::pointed(),
        )
        .order_by(Post::updated_at.desc())
        .order_by(Post::id.desc())
        .first()
        .await
}

#[derive(Debug, PartialEq, Eq)]
pub enum Uploaded {
    /// The draft the picture belongs to.
    Done(String),
    NotFound,
    Published,
    Scheduled,
    TooMany,
    /// Not a picture that can be kept.
    Unreadable,
}

/// How the name of a picture uploaded for an answer of a poll begins.
const ANSWER_KEY: &str = "opt_";

/// Adds a picture to a draft, making the draft first if the composer has none yet. The blocks
/// name it with the next save.
pub async fn add_picture(
    author: u64,
    client_id: &str,
    public_id: Option<&str>,
    block_key: &str,
    bytes: Vec<u8>,
) -> laravel::Result<Uploaded> {
    // An answer holds one picture, so a new one takes its place. Every other picture is a block
    // of its own, named after the one upload it came with.
    let replaces = block_key.starts_with(ANSWER_KEY);
    let existing = match public_id {
        Some(public_id) => match owned(author, public_id).await? {
            Some(post) => Some(post),
            None => return Ok(Uploaded::NotFound),
        },
        None => Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(client_id)).await?,
    };
    if let Some(post) = &existing {
        if let Some(refused) = closed_to_pictures(post.stage) {
            return Ok(refused);
        }
        // Sent again because the answer was lost: the picture is here already.
        if !replaces && under(post.id, block_key).await? {
            return Ok(Uploaded::Done(post.public_id.clone()));
        }
        let mut attached = PostAttachment::query().filter(PostAttachment::post_id.eq(post.id));
        if replaces {
            attached = attached.filter(PostAttachment::block_key.ne(block_key));
        }
        let attached = attached.count().await?;
        if attached >= laravel::config().section::<PostsConfig>().max_images as u64 {
            return Ok(Uploaded::TooMany);
        }
    }
    // Decoding and writing files stays outside the transaction.
    let Some(asset) = media::store(author, bytes).await? else {
        return Ok(Uploaded::Unreadable);
    };
    let asset_id = asset.id;
    let existing = existing.map(|post| post.id);
    let attempt = || db::transaction(async |_| attach_picture(author, client_id, existing, block_key, asset_id).await);
    let mut written = attempt().await;
    // Two first pictures at once make one draft: the second finds it.
    if matches!(&written, Err(error) if db::is_unique_violation(error)) {
        written = attempt().await;
    }
    match written {
        Ok(Ok((public_id, true))) => Ok(Uploaded::Done(public_id)),
        unused => {
            let path = asset.path.clone();
            asset.delete().await?;
            media::delete_files([path]).await?;
            unused.map(|outcome| match outcome {
                Ok((public_id, _)) => Uploaded::Done(public_id),
                Err(refused) => refused,
            })
        }
    }
}

fn closed_to_pictures(stage: PostStage) -> Option<Uploaded> {
    match stage {
        PostStage::Draft | PostStage::Shelved => None,
        PostStage::Scheduled => Some(Uploaded::Scheduled),
        _ => Some(Uploaded::Published),
    }
}

/// Puts a stored picture on the draft, as the draft stands now. Returns the post and whether
/// the picture was taken.
async fn attach_picture(
    author: u64,
    client_id: &str,
    existing: Option<u64>,
    block_key: &str,
    asset: u64,
) -> laravel::Result<Result<(String, bool), Uploaded>> {
    let found = match existing {
        Some(id) => match Post::find(id).await? {
            Some(post) => Some(post),
            None => return Ok(Err(Uploaded::NotFound)),
        },
        None => Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(client_id)).await?,
    };
    let post = match found {
        // It may have gone out while the file was being written.
        Some(post) => match closed_to_pictures(post.stage) {
            Some(refused) => return Ok(Err(refused)),
            None => post,
        },
        None => {
            let mut post = new_post(author, client_id).await?;
            let choice = audience::default_choice(author).await?;
            audience::store(&mut post, &choice).await?;
            post
        }
    };
    let replaces = block_key.starts_with(ANSWER_KEY);
    let rows = PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post.id))
        .get()
        .await?;
    let mut position = 0_i64;
    let mut replaced = Vec::new();
    for row in rows.into_iter() {
        if row.block_key != block_key {
            position += 1;
        } else if replaces {
            replaced.push(row.media_asset_id);
            row.delete().await?;
        } else {
            // The same upload arrived twice at once: the first one stays.
            return Ok(Ok((post.public_id.clone(), false)));
        }
    }
    media::mark_loose(&replaced, Some(now())).await?;
    create!(PostAttachment {
        post_id: post.id,
        media_asset_id: asset,
        block_key: block_key,
        position: position,
        alt: "",
    })
    .await?;

    Ok(Ok((post.public_id.clone(), true)))
}

/// Whether a picture of the post was uploaded under this block's name.
async fn under(post: u64, block_key: &str) -> laravel::Result<bool> {
    PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post) & PostAttachment::block_key.eq(block_key))
        .exists()
        .await
}
