//! The stored versions of a post. Every save adds one; named points, checkpoints and what was
//! published stay, older plain saves are pruned.

use std::collections::HashSet;

use laravel::db::col;
use laravel::model::{create, update};

use super::content::{self, Block};
use crate::models::{EditKind, MediaAsset, Post, PostAttachment, PostRevision, RevisionKind};

/// The most plain saves kept of one post, besides the first one.
const KEPT_SAVES: usize = 20;
/// The most checkpoints without a name kept of one post. Named points are never pruned.
const KEPT_CHECKPOINTS: usize = 30;

/// What a revision says about itself beyond its blocks.
#[derive(Clone, Debug, Default)]
pub struct About {
    pub name: Option<String>,
    pub note: Option<String>,
    pub edit_kind: Option<EditKind>,
}

pub fn parse(revision: &PostRevision) -> Vec<Block> {
    serde_json::from_str(&revision.blocks).unwrap_or_default()
}

pub async fn latest(post: &Post) -> laravel::Result<Option<PostRevision>> {
    match post.current_revision_id {
        Some(id) => PostRevision::find(id).await,
        None => Ok(None),
    }
}

/// The blocks of the post as it stands.
pub async fn blocks_of(post: &Post) -> laravel::Result<Vec<Block>> {
    Ok(latest(post).await?.as_ref().map(parse).unwrap_or_default())
}

async fn next_number(post: u64) -> laravel::Result<i64> {
    Ok(PostRevision::query()
        .filter(PostRevision::post_id.eq(post))
        .order_by(PostRevision::number.desc())
        .first()
        .await?
        .map_or(1, |revision| revision.number + 1))
}

async fn store(
    post: &Post,
    editor: u64,
    blocks: &[Block],
    kind: RevisionKind,
    about: About,
) -> laravel::Result<PostRevision> {
    create!(PostRevision {
        post_id: post.id,
        number: next_number(post.id).await?,
        editor_id: editor,
        kind: kind,
        blocks: serde_json::to_string(blocks)?,
        plain_text: content::plain_text(blocks),
        post_version: post.version,
        checkpoint_name: about.name,
        note: about.note,
        edit_kind: about.edit_kind.map(|kind| kind.as_str().to_owned()),
    })
    .await
}

/// Makes these blocks the post's text, as of the version the post carries now.
pub async fn append(
    post: &mut Post,
    editor: u64,
    blocks: &[Block],
    kind: RevisionKind,
    about: About,
) -> laravel::Result<()> {
    let revision = store(post, editor, blocks, kind, about).await?;
    update!(post {
        current_revision_id: Some(revision.id)
    })
    .await?;
    prune(post).await
}

/// Keeps a state to come back to without changing the post's text.
pub async fn keep(post: &Post, editor: u64, blocks: &[Block], name: Option<String>) -> laravel::Result<()> {
    if blocks.is_empty() {
        return Ok(());
    }
    let about = About {
        name,
        ..About::default()
    };
    store(post, editor, blocks, RevisionKind::Checkpoint, about).await?;
    prune_checkpoints(post).await
}

async fn prune_checkpoints(post: &Post) -> laravel::Result<()> {
    let checkpoints = PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .filter(col("post_revisions.kind").eq("checkpoint"))
        .filter(col("post_revisions.checkpoint_name").is_null())
        .order_by(PostRevision::number.desc())
        .get()
        .await?;
    for old in checkpoints.into_iter().skip(KEPT_CHECKPOINTS) {
        old.delete().await?;
    }

    Ok(())
}

async fn prune(post: &Post) -> laravel::Result<()> {
    let saves = PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .filter(col("post_revisions.kind").eq("draft"))
        .filter(col("post_revisions.checkpoint_name").is_null())
        .order_by(PostRevision::number.desc())
        .get()
        .await?;
    // The first save stays: a composer whose first answer got lost started from it.
    let first = saves.iter().map(|revision| revision.id).next_back();
    for old in saves.into_iter().skip(KEPT_SAVES) {
        if Some(old.id) != post.current_revision_id && Some(old.id) != first {
            old.delete().await?;
        }
    }

    Ok(())
}

/// The text of the post's first save.
pub async fn first(post: &Post) -> laravel::Result<Option<Vec<Block>>> {
    Ok(PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .filter(col("post_revisions.kind").ne("checkpoint"))
        .order_by(PostRevision::number)
        .first()
        .await?
        .as_ref()
        .map(parse))
}

/// The text saved as `version`. `None` once pruned, or if that version changed no text.
pub async fn at(post: &Post, version: i64) -> laravel::Result<Option<Vec<Block>>> {
    Ok(PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .filter(col("post_revisions.kind").ne("checkpoint"))
        .filter(PostRevision::post_version.eq(version))
        .order_by(PostRevision::number.desc())
        .first()
        .await?
        .as_ref()
        .map(parse))
}

/// The pictures that something of the author still shows: an attachment of any post, the
/// present text of any post, or a point that can be gone back to.
pub async fn pictures_in_use(author: u64) -> laravel::Result<HashSet<u64>> {
    let posts = Post::query().filter(Post::author_id.eq(author)).get().await?;
    let ids: Vec<u64> = posts.iter().map(|post| post.id).collect();
    let mut used = HashSet::new();
    if ids.is_empty() {
        return Ok(used);
    }
    let attachments = PostAttachment::query()
        .filter(PostAttachment::post_id.is_in(ids.clone()))
        .get()
        .await?;
    used.extend(attachments.iter().map(|row| row.media_asset_id));
    let current: HashSet<u64> = posts.iter().filter_map(|post| post.current_revision_id).collect();
    let revisions = PostRevision::query()
        .filter(PostRevision::post_id.is_in(ids))
        .get()
        .await?;
    for revision in revisions.iter() {
        if revision.kind != RevisionKind::Draft || revision.checkpoint_name.is_some() || current.contains(&revision.id)
        {
            used.extend(content::media_of(&parse(revision)));
        }
    }

    Ok(used)
}

/// Removes those of `candidates` that nothing shows any more and returns their files, for the
/// caller to delete once the transaction is stored.
pub async fn release(author: u64, candidates: impl IntoIterator<Item = u64>) -> laravel::Result<Vec<String>> {
    let used = pictures_in_use(author).await?;
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    for id in candidates {
        if used.contains(&id) || !seen.insert(id) {
            continue;
        }
        if let Some(asset) = MediaAsset::find(id).await?
            && asset.owner_id == author
        {
            files.push(asset.path.clone());
            asset.delete().await?;
        }
    }

    Ok(files)
}
