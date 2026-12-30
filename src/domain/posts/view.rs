//! A post as a page shows it. Pages never get the stored rows.

use std::collections::HashMap;

use laravel::time::Timestamp;
use serde::Serialize;

use super::content::{Block, PictureFile};
use super::{audience, cards, coauthors, mentions, polls, revisions, share};
use crate::domain::comments::counts;
use crate::domain::friends::PersonSummary;
use crate::domain::privacy::profile::{may_see_card, may_see_card_as_told};
use crate::domain::{profiles, reactions};
use crate::models::{AVATAR_PATH, MediaAsset, Post, PostAttachment, PostStage, PostTopic, User};

/// A block as a page shows it: a picture knows where its file is.
pub type ViewBlock = Block;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: String,
    pub author: PersonSummary,
    pub blocks: Vec<ViewBlock>,
    pub language: String,
    pub topics: Vec<String>,
    pub stage: PostStage,
    pub published_at: Option<Timestamp>,
    pub edited_at: Option<Timestamp>,
    pub edit_note: Option<String>,
    /// Readers may look at how it was corrected.
    pub history_public: bool,
    /// Those who sign it with the author.
    pub coauthors: Vec<PersonSummary>,
    pub link_card: Option<cards::CardView>,
    /// Reactions as the reader is told them, where they can react.
    pub reactions: Option<reactions::Summary>,
    /// Replies the reader is shown, for a signed-in one.
    pub comments: Option<u64>,
}

/// The author as the post signs itself: publishing under one's name shows the name, while the
/// photo still follows the card.
async fn author(id: u64, viewer: Option<u64>, told: bool) -> laravel::Result<Option<PersonSummary>> {
    let (Some(user), Some(profile)) = (User::find(id).await?, profiles::find(id).await?) else {
        return Ok(None);
    };
    let avatar_url = match &user.avatar {
        Some(path) if card_shown(&user, viewer, told).await? => Some(format!("{AVATAR_PATH}/{path}")),
        _ => None,
    };

    Ok(Some(PersonSummary {
        id: user.id,
        name: user.name,
        handle: profile.handle,
        avatar_url,
    }))
}

async fn card_shown(author: &User, viewer: Option<u64>, told: bool) -> laravel::Result<bool> {
    match viewer {
        // What the author is told about a reader: that reader's own block stays unsaid.
        Some(viewer) if told => may_see_card_as_told(author, viewer).await,
        _ => may_see_card(author, viewer).await,
    }
}

/// The pictures of a post by their media asset, with their checked addresses.
pub async fn pictures(post: &Post, share: Option<&str>) -> laravel::Result<Vec<ViewBlock>> {
    let attachments = PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post.id))
        .order_by(PostAttachment::position)
        .order_by(PostAttachment::id)
        .get()
        .await?;
    let query = share.map(|token| format!("?share={token}")).unwrap_or_default();
    let mut found = Vec::new();
    for attachment in attachments.iter() {
        let Some(asset) = MediaAsset::find(attachment.media_asset_id).await? else {
            continue;
        };
        found.push(Block::Image {
            key: attachment.block_key.clone(),
            media: asset.id,
            alt: attachment.alt.clone(),
            caption: attachment.caption.clone(),
            full_width: false,
            file: Some(PictureFile {
                url: format!("/posts/{}/media/{}{query}", post.public_id, attachment.id),
                width: asset.width,
                height: asset.height,
            }),
        });
    }

    Ok(found)
}

/// Blocks as a page shows them. A picture that is gone is left out; the words are this
/// version's own, the file the one attached now.
pub fn shown(blocks: Vec<Block>, pictures: Vec<ViewBlock>) -> Vec<ViewBlock> {
    let mut files: HashMap<u64, PictureFile> = pictures
        .into_iter()
        .filter_map(|picture| match picture {
            Block::Image {
                media,
                file: Some(file),
                ..
            } => Some((media, file)),
            _ => None,
        })
        .collect();

    placed(blocks, &mut files)
}

fn placed(blocks: Vec<Block>, files: &mut HashMap<u64, PictureFile>) -> Vec<Block> {
    blocks
        .into_iter()
        .filter_map(|mut block| {
            match &mut block {
                Block::Image { media, file, .. } => *file = Some(files.remove(media)?),
                Block::Poll { poll, .. } => {
                    for option in &mut poll.options {
                        // An answer stays when its picture is gone.
                        option.file = option.media.and_then(|media| files.remove(&media));
                        if option.file.is_none() {
                            option.media = None;
                        }
                    }
                }
                Block::Columns { columns, .. } => {
                    for column in columns {
                        column.blocks = placed(std::mem::take(&mut column.blocks), files);
                    }
                }
                _ => {}
            }

            Some(block)
        })
        .collect()
}

/// The blocks as their author edits them: mentions say who is meant.
pub async fn source(post: &Post) -> laravel::Result<Vec<ViewBlock>> {
    Ok(shown(revisions::blocks_of(post).await?, pictures(post, None).await?))
}

/// The post for a reader who has already been let in; `None` if its author is gone.
pub async fn view(post: &Post, viewer: Option<u64>, share: Option<&str>) -> laravel::Result<Option<View>> {
    built(post, viewer, share, false).await
}

/// The post as the author is shown that `reader` gets it.
pub async fn preview_for(post: &Post, reader: u64) -> laravel::Result<Option<View>> {
    built(post, Some(reader), None, true).await
}

async fn built(post: &Post, viewer: Option<u64>, share: Option<&str>, told: bool) -> laravel::Result<Option<View>> {
    let Some(author) = author(post.author_id, viewer, told).await? else {
        return Ok(None);
    };
    let found = pictures(post, share).await?;
    let stored = revisions::blocks_of(post).await?;
    let link_card = cards::view(post, &stored, share).await?;
    let blocks = shown(stored, found);
    let blocks = mentions::project(post, viewer, told, blocks).await?;
    // Shared links, previews of another reader's view and visitors only read.
    let may_act = match viewer {
        Some(viewer) if !told && share.is_none() => User::find(viewer)
            .await?
            .is_some_and(|user| user.email_verified_at.is_some()),
        _ => false,
    };
    // An author looking through a reader's eyes is never shown that reader's ballot.
    let blocks = polls::present(post, viewer.filter(|_| !told), may_act, blocks).await?;
    let topics = PostTopic::query()
        .filter(PostTopic::post_id.eq(post.id))
        .order_by(PostTopic::topic)
        .get()
        .await?
        .iter()
        .map(|row| row.topic.clone())
        .collect();

    let comments = match viewer {
        Some(viewer) if !told && share.is_none() => Some(counts::visible(viewer, post).await?),
        _ => None,
    };

    let out = matches!(post.stage, PostStage::Published | PostStage::Archived);
    let reactions = match viewer {
        Some(viewer) if may_act && out => reactions::summaries(viewer, reactions::POST, &[post.id], post)
            .await?
            .remove(&post.id),
        _ => None,
    };

    Ok(Some(View {
        id: post.public_id.clone(),
        author,
        blocks,
        language: post.language.clone(),
        topics,
        stage: post.stage,
        published_at: post.published_at,
        edited_at: post.edited_at,
        edit_note: post.edit_note.clone(),
        history_public: post.history_public,
        coauthors: coauthors::credited(post, viewer).await?,
        link_card,
        reactions,
        comments,
    }))
}

/// Whether `viewer` may open the post at its address: as one of its readers, or as somebody
/// asked to sign it before it is out.
pub async fn may_open(post: &Post, viewer: Option<u64>) -> laravel::Result<bool> {
    Ok(audience::can_read(post, viewer).await? || coauthors::can_preview(post, viewer).await?)
}

/// Whether the pictures of the post are theirs to see, with a temporary link or without one.
pub async fn may_see_pictures(post: &Post, viewer: Option<u64>, link: Option<&str>) -> laravel::Result<bool> {
    if let Some(token) = link
        && share::opens(token, post, viewer).await?
    {
        return Ok(true);
    }

    may_open(post, viewer).await
}

/// The stored picture behind one attachment of the post.
pub async fn attached(post: &Post, attachment: u64) -> laravel::Result<Option<MediaAsset>> {
    let Some(row) =
        PostAttachment::first_where(PostAttachment::id.eq(attachment) & PostAttachment::post_id.eq(post.id)).await?
    else {
        return Ok(None);
    };

    MediaAsset::find(row.media_asset_id).await
}
