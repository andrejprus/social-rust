//! The card a post shows for one of its addresses. It stays only while that address is in the
//! text; switching it off keeps the address where it is.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::storage;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::content::Block;
use super::{audience, coauthors, fetch, links, owned, revisions};
use crate::config::posts::PostsConfig;
use crate::domain::media;
use crate::domain::shared::{self, Source};
use crate::events::PostChanged;
use crate::models::{EditKind, LinkCard, LinkStatus, MEDIA_DISK, Post, PostLinkCard, PostStage};

pub const MAX_TITLE: usize = 200;
pub const MAX_DESCRIPTION: usize = 500;
pub const MAX_COVER_ALT: usize = 300;
pub const VARIANTS: [&str; 2] = ["wide", "narrow"];
pub const POSITIONS: [&str; 2] = ["below", "above"];

fn key(url: &str) -> String {
    audience::hex(&Sha256::digest(url.as_bytes()))
}

fn editable(stage: PostStage) -> bool {
    matches!(stage, PostStage::Draft | PostStage::Shelved | PostStage::Published)
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub url: String,
    pub enabled: bool,
    pub variant: String,
    pub position: String,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CardSaved {
    Done,
    NotFound,
    /// Not a web address.
    BadAddress,
    /// Not one of the addresses the post names.
    NotInText,
    Choice,
}

fn said(text: Option<&str>, max: usize) -> Option<String> {
    let text: String = text?.trim().chars().take(max).collect();

    (!text.is_empty()).then_some(text)
}

async fn row(post: u64) -> laravel::Result<Option<PostLinkCard>> {
    PostLinkCard::first_where(PostLinkCard::post_id.eq(post)).await
}

/// Notes on the post what its card is about now.
pub(crate) async fn sync(post: &Post, blocks: &[Block]) -> laravel::Result<()> {
    let shown = match row(post.id).await? {
        Some(row) if row.enabled => LinkCard::find(row.link_card_id)
            .await?
            .and_then(|card| links::named(blocks, &card.url)),
        _ => None,
    };
    if shown != post.canonical_url {
        let mut post = post.clone();
        update!(post { canonical_url: shown }).await?;
    }

    Ok(())
}

/// What of the card a co-author approves.
pub(crate) async fn signed(post: u64) -> laravel::Result<Option<String>> {
    let Some(row) = row(post).await? else {
        return Ok(None);
    };
    let Some(card) = LinkCard::find(row.link_card_id).await? else {
        return Ok(None);
    };

    Ok(Some(serde_json::to_string(&(
        links::without_tracking(&card.url),
        row.title,
        row.description,
        row.enabled,
        row.variant,
        row.position,
        row.cover_path,
        row.cover_alt,
    ))?))
}

/// A card changed on a published post changes what readers see and what the co-authors
/// approved. `before` is [`signed`] from before the change.
async fn changed(post: u64, before: Option<String>) -> laravel::Result<()> {
    shared::changed(Source::Cards).await?;
    if signed(post).await? == before {
        return Ok(());
    }
    let Some(mut post) = Post::find(post)
        .await?
        .filter(|post| post.stage == PostStage::Published)
    else {
        return Ok(());
    };
    update!(post {
        edited_at: Some(laravel::now().timestamp()),
    })
    .await?;
    coauthors::reopen(post.id).await?;

    PostChanged {
        post_id: post.id,
        edit_kind: EditKind::Minor.as_str(),
    }
    .dispatch()
    .await
}

/// Chooses the address the card is about and how it looks.
pub async fn save(author: u64, public_id: &str, settings: Settings) -> laravel::Result<CardSaved> {
    let Some(address) = links::web(&settings.url) else {
        return Ok(CardSaved::BadAddress);
    };
    if !VARIANTS.contains(&settings.variant.as_str()) || !POSITIONS.contains(&settings.position.as_str()) {
        return Ok(CardSaved::Choice);
    }
    let url = address.to_string();
    let domain = address.host_str().unwrap_or_default().to_owned();
    let previews = laravel::config().section::<PostsConfig>().link_previews;
    let saved = db::transaction(async |_| {
        let Some(post) = owned(author, public_id).await?.filter(|post| editable(post.stage)) else {
            return Ok(Err(CardSaved::NotFound));
        };
        let blocks = revisions::blocks_of(&post).await?;
        if !links::of(&blocks).contains(&url) {
            return Ok(Err(CardSaved::NotInText));
        }
        let card = LinkCard::first_or_create(
            LinkCard::url_key.eq(key(&url)),
            create!(LinkCard {
                url_key: key(&url),
                url: url.clone(),
                domain: domain.clone(),
                status: if previews {
                    LinkStatus::Pending
                } else {
                    LinkStatus::Manual
                },
            }),
        )
        .await?;
        let before = signed(post.id).await?;
        let title = said(settings.title.as_deref(), MAX_TITLE);
        let description = said(settings.description.as_deref(), MAX_DESCRIPTION);
        match row(post.id).await? {
            Some(mut row) => {
                update!(row {
                    link_card_id: card.id,
                    title: title,
                    description: description,
                    enabled: settings.enabled,
                    variant: settings.variant.clone(),
                    position: settings.position.clone(),
                })
                .await?;
            }
            None => {
                create!(PostLinkCard {
                    post_id: post.id,
                    link_card_id: card.id,
                    title: title,
                    description: description,
                    enabled: settings.enabled,
                    variant: settings.variant.clone(),
                    position: settings.position.clone(),
                })
                .await?;
            }
        }
        sync(&post, &blocks).await?;
        changed(post.id, before).await?;

        Ok(Ok(card))
    })
    .await?;

    match saved {
        Ok(card) => {
            fetch::queue_if_due(&card).await?;
            Ok(CardSaved::Done)
        }
        Err(refused) => Ok(refused),
    }
}

/// Takes the card off the post altogether, with what was written for it.
pub async fn remove(author: u64, public_id: &str) -> laravel::Result<bool> {
    let Some(post) = owned(author, public_id).await?.filter(|post| editable(post.stage)) else {
        return Ok(false);
    };
    let Some(row) = row(post.id).await? else {
        return Ok(false);
    };
    let cover = row.cover_path.clone();
    db::transaction(async |_| {
        let before = signed(post.id).await?;
        if let Some(row) = self::row(post.id).await? {
            row.delete().await?;
        }
        sync(&post, &revisions::blocks_of(&post).await?).await?;

        changed(post.id, before).await
    })
    .await?;
    forget(cover).await?;

    Ok(true)
}

/// Deletes a cover no card shows any more; branches of a post share theirs.
pub(crate) async fn forget(path: Option<String>) -> laravel::Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    let used = PostLinkCard::query()
        .filter(col("post_link_cards.cover_path").eq(path.as_str()))
        .exists()
        .await?;
    if !used {
        media::delete_files([path]).await?;
    }

    Ok(())
}

/// The covers of every post of one account, to remove with it.
pub async fn covers_of(author: u64) -> laravel::Result<Vec<String>> {
    Ok(PostLinkCard::query()
        .filter(
            col("post_link_cards.post_id").is_in(
                db::table("posts")
                    .select(["id"])
                    .filter(col("posts.author_id").eq(author)),
            ),
        )
        .filter(col("post_link_cards.cover_path").is_not_null())
        .get()
        .await?
        .iter()
        .filter_map(|row| row.cover_path.clone())
        .collect())
}

/// Gives a branch the card of the post it was made from.
pub(crate) async fn copy(from: u64, to: u64) -> laravel::Result<()> {
    if let Some(source) = row(from).await? {
        create!(PostLinkCard {
            post_id: to,
            link_card_id: source.link_card_id,
            title: source.title.clone(),
            description: source.description.clone(),
            enabled: source.enabled,
            variant: source.variant.clone(),
            position: source.position.clone(),
            cover_path: source.cover_path.clone(),
            cover_alt: source.cover_alt.clone(),
        })
        .await?;
    }

    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum CoverSaved {
    Done,
    /// No card to put it on.
    NotFound,
    /// Not a picture that can be kept.
    Picture,
    /// Without words for those who cannot see it.
    Alt,
}

/// The author's own picture instead of the page's, always with a description.
pub async fn set_cover(author: u64, public_id: &str, bytes: Vec<u8>, alt: &str) -> laravel::Result<CoverSaved> {
    let Some(alt) = said(Some(alt), MAX_COVER_ALT) else {
        return Ok(CoverSaved::Alt);
    };
    let Some(post) = owned(author, public_id).await?.filter(|post| editable(post.stage)) else {
        return Ok(CoverSaved::NotFound);
    };
    let Some(mut row) = row(post.id).await? else {
        return Ok(CoverSaved::NotFound);
    };
    let encoded = tokio::task::spawn_blocking(move || media::reencode(&bytes))
        .await
        .map_err(std::io::Error::other)?;
    let Some(encoded) = encoded else {
        return Ok(CoverSaved::Picture);
    };
    let path = format!("card-{}.{}", laravel::str::random(24), encoded.extension);
    storage::disk(MEDIA_DISK)?.put(&path, encoded.bytes).await?;
    let old = row.cover_path.clone();
    db::transaction(async |_| {
        let before = signed(post.id).await?;
        update!(row {
            cover_path: Some(path.clone()),
            cover_alt: Some(alt.clone()),
        })
        .await?;

        changed(post.id, before).await
    })
    .await?;
    forget(old).await?;

    Ok(CoverSaved::Done)
}

pub async fn remove_cover(author: u64, public_id: &str) -> laravel::Result<bool> {
    let Some(post) = owned(author, public_id).await?.filter(|post| editable(post.stage)) else {
        return Ok(false);
    };
    let Some(mut row) = row(post.id).await? else {
        return Ok(false);
    };
    let old = row.cover_path.clone();
    db::transaction(async |_| {
        let before = signed(post.id).await?;
        update!(row {
            cover_path: None::<String>,
            cover_alt: None::<String>,
        })
        .await?;

        changed(post.id, before).await
    })
    .await?;
    forget(old).await?;

    Ok(true)
}

/// The card as a reader gets it. Pictures come from this application, never from the site.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardView {
    pub url: String,
    /// Written by the author and not by the page, so not in the page's language.
    pub own_title: bool,
    pub own_description: bool,
    pub domain: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub lang: Option<String>,
    pub icon_url: Option<String>,
    pub cover_url: Option<String>,
    pub cover_alt: Option<String>,
    pub variant: String,
    pub position: String,
}

pub async fn view(post: &Post, blocks: &[Block], share: Option<&str>) -> laravel::Result<Option<CardView>> {
    // The same for every reader of the same address: who may open the post is asked before.
    let named = Sha256::digest(format!("{share:?}|{:?}", links::of(blocks)));
    let named: String = named.iter().take(12).map(|byte| format!("{byte:02x}")).collect();
    let what = format!("card:{}:{named}", post.id);
    let sources = [Source::Cards];

    shared::remember(shared::EVERYONE, &what, &sources, shared::CHOICES_MINUTES, || {
        shown(post, blocks, share)
    })
    .await
}

async fn shown(post: &Post, blocks: &[Block], share: Option<&str>) -> laravel::Result<Option<CardView>> {
    let Some(row) = row(post.id).await?.filter(|row| row.enabled) else {
        return Ok(None);
    };
    let Some(card) = LinkCard::find(row.link_card_id).await? else {
        return Ok(None);
    };
    let Some(url) = links::named(blocks, &card.url) else {
        return Ok(None);
    };
    let query = share.map(|token| format!("?share={token}")).unwrap_or_default();
    let file = |kind: &str| format!("/posts/{}/link-card/{kind}{query}", post.public_id);
    let cover = if row.cover_path.is_some() {
        Some((file("cover"), row.cover_alt.clone()))
    } else {
        // The page's own picture says nothing a reader could miss.
        card.image_path.as_ref().map(|_| (file("image"), None))
    };
    let (cover_url, cover_alt) = cover.map_or((None, None), |(url, alt)| (Some(url), alt));

    Ok(Some(CardView {
        url,
        own_title: row.title.is_some(),
        own_description: row.description.is_some(),
        domain: card.domain,
        title: row.title.or(card.title),
        description: row.description.or(card.description),
        publisher: card.publisher,
        lang: card.lang,
        icon_url: card.icon_path.as_ref().map(|_| file("icon")),
        cover_url,
        cover_alt,
        variant: row.variant,
        position: row.position,
    }))
}

/// The stored file behind one of the card's pictures, for a reader already let in.
pub async fn picture(post: &Post, kind: &str) -> laravel::Result<Option<String>> {
    let Some(row) = row(post.id).await?.filter(|row| row.enabled) else {
        return Ok(None);
    };
    let Some(card) = LinkCard::find(row.link_card_id).await? else {
        return Ok(None);
    };
    // The same rule as for showing the card: its address has to be in the text still.
    if links::named(&revisions::blocks_of(post).await?, &card.url).is_none() {
        return Ok(None);
    }

    Ok(match kind {
        "cover" => row.cover_path,
        "icon" => card.icon_path,
        "image" => card.image_path,
        _ => None,
    })
}

/// Removes the addresses no post has a card for, with what was fetched for them: left over
/// once a post is purged or an account is gone.
pub(crate) async fn sweep() -> laravel::Result<()> {
    let orphans = LinkCard::query()
        .filter(!col("link_cards.id").is_in(db::table("post_link_cards").select(["link_card_id"])))
        .limit(500)
        .get()
        .await?;
    for card in orphans.into_iter() {
        let files: Vec<String> = [card.icon_path.clone(), card.image_path.clone()]
            .into_iter()
            .flatten()
            .collect();
        card.delete().await?;
        media::delete_files(files).await?;
    }

    Ok(())
}

/// What the author's card form starts from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Editing {
    /// The addresses of the post, in reading order.
    pub addresses: Vec<String>,
    pub url: Option<String>,
    pub enabled: bool,
    pub variant: String,
    pub position: String,
    pub title: String,
    pub description: String,
    pub has_cover: bool,
    pub cover_alt: String,
    pub status: Option<LinkStatus>,
    /// When the page was last asked, to notice the answer to a refresh.
    pub fetched_at: Option<laravel::time::Timestamp>,
    /// Whether this application asks sites to describe themselves.
    pub previews: bool,
}

pub async fn editing(post: &Post) -> laravel::Result<Option<Editing>> {
    if !editable(post.stage) {
        return Ok(None);
    }
    let blocks = revisions::blocks_of(post).await?;
    let addresses = links::of(&blocks);
    let row = row(post.id).await?;
    if addresses.is_empty() && row.is_none() {
        return Ok(None);
    }
    let card = match &row {
        Some(row) => LinkCard::find(row.link_card_id).await?,
        None => None,
    };
    // A picture or text grown old is looked at again when its author comes back to it.
    if let Some(card) = &card {
        fetch::queue_if_due(card).await?;
    }

    Ok(Some(Editing {
        url: card
            .as_ref()
            .map(|card| links::named(&blocks, &card.url).unwrap_or_else(|| card.url.clone())),
        status: card.as_ref().map(|card| card.status),
        fetched_at: card.as_ref().and_then(|card| card.fetched_at),
        previews: laravel::config().section::<PostsConfig>().link_previews,
        addresses,
        enabled: row.as_ref().is_none_or(|row| row.enabled),
        variant: row
            .as_ref()
            .map_or_else(|| "wide".to_owned(), |row| row.variant.clone()),
        position: row
            .as_ref()
            .map_or_else(|| "below".to_owned(), |row| row.position.clone()),
        title: row.as_ref().and_then(|row| row.title.clone()).unwrap_or_default(),
        description: row.as_ref().and_then(|row| row.description.clone()).unwrap_or_default(),
        has_cover: row.as_ref().is_some_and(|row| row.cover_path.is_some()),
        cover_alt: row.and_then(|row| row.cover_alt).unwrap_or_default(),
    }))
}

/// The card of the author's post, to describe its page anew.
pub async fn owned_card(author: u64, public_id: &str) -> laravel::Result<Option<LinkCard>> {
    let Some(post) = owned(author, public_id).await? else {
        return Ok(None);
    };
    let Some(row) = row(post.id).await? else {
        return Ok(None);
    };

    LinkCard::find(row.link_card_id).await
}
