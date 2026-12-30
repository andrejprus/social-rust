//! The own picture of a set, in place of one of the built-in covers. It lies on the private
//! disk; the set's owner and whoever holds its link see it. A branch or a copy of the set
//! shows the same file, which goes once no set shows it.

use laravel::db::{self, col};
use laravel::model::update;
use serde::Serialize;

use super::sets;
use crate::domain::media;
use crate::domain::shared::{self, Source};
use crate::models::FeedSet;

pub const MAX_ALT: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Done,
    NotFound,
    /// Not a picture that can be kept.
    Picture,
    /// Without words for those who cannot see it.
    Alt,
}

/// A set's picture as a page gets it.
#[derive(Debug, Serialize)]
pub struct Picture {
    pub url: String,
    pub alt: String,
}

/// The picture of `set`, where it has one; `share` is the link it is looked at through.
pub fn picture(set: &FeedSet, share: Option<&str>) -> Option<Picture> {
    let path = set.cover_path.as_deref()?;
    // Another file is another address, so that a changed picture is seen at once.
    let version = path.strip_prefix("set-").unwrap_or(path).get(..8).unwrap_or_default();
    let share = share.map(|token| format!("&share={token}")).unwrap_or_default();

    Some(Picture {
        url: format!("/feed/sets/{}/cover?v={version}{share}", set.id),
        alt: set.cover_alt.clone().unwrap_or_default(),
    })
}

/// The file to hand to `viewer`: of their own set, or of the one the link `share` leads to.
pub async fn path_for(viewer: u64, id: u64, share: Option<&str>) -> laravel::Result<Option<String>> {
    let set = match share {
        Some(token) => sets::shared(viewer, token).await?.filter(|set| set.id == id),
        None => sets::own(viewer, id).await?,
    };

    Ok(set.and_then(|set| set.cover_path))
}

/// Puts the owner's picture on a set, always with words for it.
pub async fn set(owner: u64, id: u64, bytes: Vec<u8>, alt: &str) -> laravel::Result<Saved> {
    let alt = alt.split_whitespace().collect::<Vec<_>>().join(" ");
    if alt.is_empty() || alt.chars().count() > MAX_ALT {
        return Ok(Saved::Alt);
    }
    if sets::own(owner, id).await?.is_none() {
        return Ok(Saved::NotFound);
    }
    let Some(kept) = media::keep(&format!("set-{}", laravel::str::random(24)), bytes).await? else {
        return Ok(Saved::Picture);
    };
    let Some(old) = put(owner, id, Some(kept.path.clone()), Some(alt)).await? else {
        media::delete_files([kept.path]).await?;
        return Ok(Saved::NotFound);
    };
    forget(old).await?;

    Ok(Saved::Done)
}

/// Goes back to the built-in cover. `false` if the set is not the owner's.
pub async fn remove(owner: u64, id: u64) -> laravel::Result<bool> {
    let Some(old) = put(owner, id, None, None).await? else {
        return Ok(false);
    };
    forget(old).await?;

    Ok(true)
}

/// Writes what a set shows and answers with the file it showed; `None` for no such set.
async fn put(
    owner: u64,
    id: u64,
    path: Option<String>,
    alt: Option<String>,
) -> laravel::Result<Option<Option<String>>> {
    shared::then_changed(Source::Own(owner), async {
        db::transaction(async |_| {
            let Some(mut set) = sets::own(owner, id).await? else {
                return Ok(None);
            };
            let old = set.cover_path.clone();
            update!(set {
                cover_path: path.clone(),
                cover_alt: alt.clone(),
            })
            .await?;

            Ok(Some(old))
        })
        .await
    })
    .await
}

/// Deletes a picture no set shows any more. Call after the change has committed.
pub async fn forget(path: Option<String>) -> laravel::Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    let used = FeedSet::query()
        .filter(col("feed_sets.cover_path").eq(path.as_str()))
        .exists()
        .await?;
    if !used {
        media::delete_files([path]).await?;
    }

    Ok(())
}

/// The pictures of one account's sets, to let go of once the account is gone.
pub async fn files_of(owner: u64) -> laravel::Result<Vec<String>> {
    Ok(FeedSet::query()
        .filter(FeedSet::user_id.eq(owner))
        .filter(col("feed_sets.cover_path").is_not_null())
        .get()
        .await?
        .iter()
        .filter_map(|set| set.cover_path.clone())
        .collect())
}
