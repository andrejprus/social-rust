//! Writing a post: drafts, publication, taking it back and its pictures.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use super::audience::{self, Choice, ChoiceError, Reach};
use super::content::{self, Block, ContentError};
use super::jobs::AnnouncePost;
use super::{LANGUAGES, owned};
use crate::config::posts::PostsConfig;
use crate::domain::{media, onboarding};
use crate::events::PostWithdrawn;
use crate::models::{MediaAsset, MediaStatus, Post, PostAttachment, PostRevision, PostStage, PostTopic, RevisionKind};

fn now() -> Timestamp {
    laravel::now().timestamp()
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
    /// Keeps the text as it was before this save, for when something is cleared.
    pub checkpoint: bool,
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
    },
    NotFound,
    /// Saved from somewhere else meanwhile.
    Stale,
    /// A published post is not a draft.
    Published,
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
async fn pictures_usable(author: u64, blocks: &[Block]) -> laravel::Result<bool> {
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

async fn latest_revision(post: &Post) -> laravel::Result<Option<PostRevision>> {
    match post.current_revision_id {
        Some(id) => PostRevision::find(id).await,
        None => Ok(None),
    }
}

async fn next_number(post: u64) -> laravel::Result<i64> {
    Ok(PostRevision::query()
        .filter(PostRevision::post_id.eq(post))
        .order_by(PostRevision::number.desc())
        .first()
        .await?
        .map_or(1, |revision| revision.number + 1))
}

/// The blocks of the post as it stands.
pub async fn blocks_of(post: &Post) -> laravel::Result<Vec<Block>> {
    Ok(latest_revision(post)
        .await?
        .map(|revision| serde_json::from_str(&revision.blocks))
        .transpose()?
        .unwrap_or_default())
}

async fn write_revision(post: &mut Post, blocks: &[Block], kind: RevisionKind) -> laravel::Result<()> {
    let json = serde_json::to_string(blocks)?;
    let plain = content::plain_text(blocks);
    if let Some(mut revision) = latest_revision(post).await? {
        update!(revision {
            blocks: json,
            plain_text: plain,
            kind: kind,
        })
        .await?;
        return Ok(());
    }
    let revision = create!(PostRevision {
        post_id: post.id,
        number: next_number(post.id).await?,
        editor_id: post.author_id,
        kind: kind,
        blocks: json,
        plain_text: plain,
    })
    .await?;
    update!(post {
        current_revision_id: Some(revision.id)
    })
    .await?;

    Ok(())
}

async fn keep_checkpoint(post: &Post) -> laravel::Result<()> {
    let Some(revision) = latest_revision(post).await? else {
        return Ok(());
    };
    if revision.plain_text.is_empty() && revision.blocks == "[]" {
        return Ok(());
    }
    create!(PostRevision {
        post_id: post.id,
        number: next_number(post.id).await?,
        editor_id: post.author_id,
        kind: RevisionKind::Checkpoint,
        blocks: revision.blocks.clone(),
        plain_text: revision.plain_text.clone(),
    })
    .await?;

    Ok(())
}

/// Makes the attachment rows mirror the picture blocks. A picture that is no longer used
/// keeps its file: a checkpoint may still name it, and it goes with the draft or account.
async fn attach(post: u64, blocks: &[Block]) -> laravel::Result<()> {
    let mut kept = Vec::new();
    for (position, block) in (0_i64..).zip(blocks) {
        let Block::Image {
            key,
            media,
            alt,
            caption,
        } = block
        else {
            continue;
        };
        kept.push(*media);
        let existing = PostAttachment::query()
            .filter(PostAttachment::post_id.eq(post) & PostAttachment::media_asset_id.eq(*media))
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
                    media_asset_id: *media,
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
    for row in rows.into_iter() {
        if !kept.contains(&row.media_asset_id) {
            row.delete().await?;
        }
    }

    Ok(())
}

async fn label(post: u64, topics: &[String]) -> laravel::Result<()> {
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

async fn new_post(author: u64, client_id: &str) -> laravel::Result<Post> {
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
        if post.stage == PostStage::Published {
            // The same submission again: it was published by the first.
            return Ok(match target {
                Target::New(_) => Saved::Done {
                    public_id: post.public_id.clone(),
                    published: true,
                },
                Target::Existing(..) => Saved::Published,
            });
        }
        if let Target::Existing(_, version) = target
            && *version != post.version
        {
            return Ok(Saved::Stale);
        }
    }

    let config = laravel::config();
    let limits = config.section::<PostsConfig>();
    let blocks = content::normalize(submission.blocks.clone());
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
    if submission.keep_members && !choice.include_circles.is_empty() {
        // Checked first, so that only the author's own circles are ever read.
        if let Some(error) = audience::check(author, &choice, &kept).await? {
            return Ok(Saved::Audience(error));
        }
        let members = audience::members_today(author, &choice.include_circles).await?;
        choice.include_people.extend(members);
        choice.include_circles.clear();
        choice = choice.tidied();
    }
    if let Some(error) = audience::check(author, &choice, &kept).await? {
        return Ok(Saved::Audience(error));
    }
    if submission.publish {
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
            if submission.checkpoint {
                keep_checkpoint(&post).await?;
            }
            let next = post.version + 1;
            update!(post { version: next }).await?;
            post
        }
        None => match target {
            Target::New(client_id) => new_post(author, client_id).await?,
            Target::Existing(..) => return Ok(Saved::NotFound),
        },
    };
    let kind = if submission.publish {
        RevisionKind::Published
    } else {
        RevisionKind::Draft
    };
    write_revision(&mut post, &blocks, kind).await?;
    attach(post.id, &blocks).await?;
    label(post.id, &topics).await?;
    audience::store(&mut post, &choice).await?;
    update!(post {
        language: language,
        plain_text: content::plain_text(&blocks),
        format: content::format(&blocks),
    })
    .await?;
    if submission.publish {
        let published = now();
        let undo = limits.undo_seconds.max(0);
        update!(post {
            stage: PostStage::Published,
            published_at: Some(published),
            announce_at: Some(published + undo.seconds()),
        })
        .await?;
        AnnouncePost {
            post_id: post.id,
            published_at: published,
        }
        .dispatch()
        .delay(undo.seconds())
        .await?;
    }

    Ok(Saved::Done {
        public_id: post.public_id.clone(),
        published: submission.publish,
    })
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
        })
        .await?;
        if let Some(mut revision) = latest_revision(&post).await? {
            update!(revision {
                kind: RevisionKind::Draft
            })
            .await?;
        }
        audience::revoke_links(post.id).await?;
        PostWithdrawn { post_id: post.id }.dispatch().await?;

        Ok(Undone::Done)
    })
    .await
}

/// Deletes a draft with the pictures only it used. `false` if there is no such draft of the
/// author.
pub async fn discard(author: u64, public_id: &str) -> laravel::Result<bool> {
    let files = db::transaction(async |_| {
        let Some(post) = owned(author, public_id).await? else {
            return Ok(None);
        };
        if post.stage != PostStage::Draft {
            return Ok(None);
        }
        let mut used: Vec<u64> = PostAttachment::query()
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
            let blocks: Vec<Block> = serde_json::from_str(&revision.blocks).unwrap_or_default();
            used.extend(content::media_of(&blocks));
        }
        used.sort_unstable();
        used.dedup();
        post.delete().await?;
        let mut files = Vec::new();
        for id in used {
            let elsewhere = PostAttachment::query()
                .filter(PostAttachment::media_asset_id.eq(id))
                .exists()
                .await?;
            if !elsewhere
                && let Some(asset) = MediaAsset::find(id).await?
                && asset.owner_id == author
            {
                files.push(asset.path.clone());
                asset.delete().await?;
            }
        }

        Ok(Some(files))
    })
    .await?;
    let Some(files) = files else {
        return Ok(false);
    };
    media::delete_files(files).await?;

    Ok(true)
}

/// The newest draft of the author that holds something, to carry on with.
pub async fn latest_draft(author: u64) -> laravel::Result<Option<Post>> {
    Post::query()
        .filter(Post::author_id.eq(author))
        .filter(col("posts.stage").eq("draft"))
        .filter(
            col("posts.plain_text").ne("") | col("posts.id").is_in(db::table("post_attachments").select(["post_id"])),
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
    TooMany,
    /// Not a picture that can be kept.
    Unreadable,
}

/// Adds a picture to a draft, making the draft first if the composer has none yet. The blocks
/// name it with the next save.
pub async fn add_picture(
    author: u64,
    client_id: &str,
    public_id: Option<&str>,
    block_key: &str,
    bytes: Vec<u8>,
) -> laravel::Result<Uploaded> {
    let existing = match public_id {
        Some(public_id) => match owned(author, public_id).await? {
            Some(post) => Some(post),
            None => return Ok(Uploaded::NotFound),
        },
        None => Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(client_id)).await?,
    };
    if let Some(post) = &existing {
        if post.stage != PostStage::Draft {
            return Ok(Uploaded::Published);
        }
        let attached = PostAttachment::query()
            .filter(PostAttachment::post_id.eq(post.id))
            .count()
            .await?;
        if attached >= laravel::config().section::<PostsConfig>().max_images as u64 {
            return Ok(Uploaded::TooMany);
        }
    }
    // Decoding and writing files stays outside the transaction.
    let Some(asset) = media::store(author, bytes).await? else {
        return Ok(Uploaded::Unreadable);
    };
    let asset_id = asset.id;
    let written = db::transaction(async |_| {
        let post = match existing {
            Some(post) => post,
            None => {
                let mut post = new_post(author, client_id).await?;
                let choice = audience::default_choice(author).await?;
                audience::store(&mut post, &choice).await?;
                post
            }
        };
        let position = PostAttachment::query()
            .filter(PostAttachment::post_id.eq(post.id))
            .count()
            .await?;
        create!(PostAttachment {
            post_id: post.id,
            media_asset_id: asset_id,
            block_key: block_key,
            position: i64::try_from(position).unwrap_or_default(),
            alt: "",
        })
        .await?;

        Ok(post.public_id.clone())
    })
    .await;
    match written {
        Ok(public_id) => Ok(Uploaded::Done(public_id)),
        Err(error) => {
            let path = asset.path.clone();
            asset.delete().await?;
            media::delete_files([path]).await?;
            Err(error)
        }
    }
}
