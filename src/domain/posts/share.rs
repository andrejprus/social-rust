//! Temporary links, embedding and the public catalogue: the ways a post can travel. None of
//! them ever opens more than the post's own audience and exclusions allow.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::audience::{self, Choice};
use super::owned;
use crate::domain::accounts;
use crate::domain::privacy::{self, Rule, decide, policy};
use crate::models::{Audience, Post, PostShareLink, PostStage, User};

/// How long a link may be made to live, in days.
pub const LIFETIMES: [i64; 3] = [1, 7, 30];
const TOKEN_LENGTH: usize = 40;
/// The most live links of one post.
const MAX_LINKS: u64 = 10;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn hash(token: &str) -> String {
    audience::hex(&Sha256::digest(token.as_bytes()))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Linked {
    /// The token, shown once.
    Done(String),
    NotFound,
    /// Only a published post that others may read at all can be linked to.
    NotAllowed,
    TooMany,
}

pub async fn create_link(author: u64, public_id: &str, days: i64) -> laravel::Result<Linked> {
    db::transaction(async |_| {
        let Some(post) = owned(author, public_id).await? else {
            return Ok(Linked::NotFound);
        };
        let open = post.stage == PostStage::Published
            && Audience::parse(&post.audience).is_some_and(|audience| audience != Audience::OnlyMe);
        if !open || !LIFETIMES.contains(&days) {
            return Ok(Linked::NotAllowed);
        }
        let live = PostShareLink::query()
            .filter(PostShareLink::post_id.eq(post.id))
            .filter(col("post_share_links.revoked_at").is_null())
            .filter(col("post_share_links.expires_at").gt(now()))
            .count()
            .await?;
        if live >= MAX_LINKS {
            return Ok(Linked::TooMany);
        }
        let token = laravel::str::random(TOKEN_LENGTH);
        create!(PostShareLink {
            post_id: post.id,
            token_hash: hash(&token),
            expires_at: now() + (days * 24).hours(),
        })
        .await?;

        Ok(Linked::Done(token))
    })
    .await
}

/// Ends a link of the author's own post. `false` if there is none.
pub async fn revoke(author: u64, public_id: &str, link: u64) -> laravel::Result<bool> {
    let Some(post) = owned(author, public_id).await? else {
        return Ok(false);
    };
    let Some(mut link) =
        PostShareLink::first_where(PostShareLink::id.eq(link) & PostShareLink::post_id.eq(post.id)).await?
    else {
        return Ok(false);
    };
    if link.revoked_at.is_none() {
        update!(link {
            revoked_at: Some(now())
        })
        .await?;
    }

    Ok(true)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkRow {
    pub id: u64,
    pub expires_at: Timestamp,
    pub live: bool,
    pub revoked: bool,
    pub created_at: Timestamp,
}

pub async fn links(post: u64) -> laravel::Result<Vec<LinkRow>> {
    Ok(PostShareLink::query()
        .filter(PostShareLink::post_id.eq(post))
        .order_by(PostShareLink::id.desc())
        .limit(20)
        .get()
        .await?
        .iter()
        .map(|link| LinkRow {
            id: link.id,
            expires_at: link.expires_at,
            live: link.revoked_at.is_none() && link.expires_at > now(),
            revoked: link.revoked_at.is_some(),
            created_at: link.created_at,
        })
        .collect())
}

/// What a token leads to.
pub enum Opened {
    Post(Box<Post>),
    /// A link that was made, and no longer shows anything. Why is not told.
    Gone,
    Unknown,
}

/// The post a link opens for this reader, if it still opens it. The link stands in for the
/// audience only: never for a block, an exclusion, limited mode or a post kept to oneself,
/// and an excluded person gains nothing by signing out.
pub async fn open(token: &str, viewer: Option<u64>) -> laravel::Result<Opened> {
    let Some(link) = PostShareLink::first_where(PostShareLink::token_hash.eq(hash(token))).await? else {
        return Ok(Opened::Unknown);
    };
    if link.revoked_at.is_some() || link.expires_at <= now() {
        return Ok(Opened::Gone);
    }
    let Some(post) = Post::find(link.post_id).await? else {
        return Ok(Opened::Gone);
    };
    Ok(if grants(&post, viewer).await? {
        Opened::Post(Box::new(post))
    } else {
        Opened::Gone
    })
}

async fn grants(post: &Post, viewer: Option<u64>) -> laravel::Result<bool> {
    if post.stage == PostStage::Trashed {
        return Ok(false);
    }
    if viewer == Some(post.author_id) {
        return Ok(true);
    }
    let published = post.stage == PostStage::Published && !super::expiry::ended(post);
    if !published || Audience::parse(&post.audience).is_none_or(|a| a == Audience::OnlyMe) {
        return Ok(false);
    }
    let Some(author) = User::find(post.author_id).await? else {
        return Ok(false);
    };
    if !accounts::is_visible(&author) {
        return Ok(false);
    }
    let stored = audience::stored(post).await?;
    let rule = Rule {
        audience: Some(Audience::Everyone),
        deny_members: stored.exclude_people,
        deny_lists: stored.exclude_circles,
        limited: policy::settings(post.author_id)
            .await?
            .is_some_and(|settings| settings.limited_mode),
        ..Rule::default()
    };
    let relation = privacy::relation(post.author_id, viewer).await?;

    Ok(decide(&rule, &relation).allowed)
}

/// The same answer for a link already opened, for the pictures of the post.
pub async fn opens(token: &str, post: &Post, viewer: Option<u64>) -> laravel::Result<bool> {
    Ok(matches!(open(token, viewer).await?, Opened::Post(opened) if opened.id == post.id))
}

/// Whether the post may be shown inside another site: published, open to everyone and allowed
/// by its author. Asked as a signed-out visitor, whoever is looking.
pub async fn embeddable(post: &Post) -> laravel::Result<bool> {
    let choice: Choice = audience::stored(post).await?;

    Ok(choice.audience == Audience::Everyone && choice.allow_embed && audience::can_read(post, None).await?)
}

/// Whether the post may be passed on by others, for the reposts package and share controls.
pub async fn may_repost(post: &Post, target: Audience) -> laravel::Result<bool> {
    let rule = audience::rule(post).await?;

    Ok(post.stage == PostStage::Published && policy::may_share(&rule, target))
}

/// The posts a public catalogue may show: open to everyone and offered to it by their author.
pub async fn public_catalog() -> laravel::Result<Vec<Post>> {
    Ok(Post::query()
        .filter(audience::readable_by(None))
        .filter(col("posts.in_catalog").eq(true))
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Whether search engines may list the permalink.
pub async fn indexable(post: &Post) -> laravel::Result<bool> {
    Ok(post.indexable && audience::can_read(post, None).await?)
}
