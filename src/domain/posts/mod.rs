//! Posts: what a member publishes, who may read it and how it is shown.

pub mod audience;
pub mod blocks;
pub mod bulk;
pub mod cards;
pub mod coauthors;
pub mod content;
pub mod drafts;
pub mod expiry;
pub mod fetch;
pub mod jobs;
pub mod life;
pub mod links;
pub mod list;
pub mod mentions;
pub mod merge;
pub mod polls;
pub mod preview;
pub mod revisions;
pub mod schedule;
pub mod share;
pub mod view;
pub mod write;

use laravel::db::col;
use laravel::model::update;

use crate::models::{Post, PostStage, User};

/// The languages a post can be marked with. Their names are the `language.<code>` strings.
pub const LANGUAGES: [&str; 10] = ["en", "lt", "lv", "et", "pl", "de", "fr", "es", "ru", "uk"];

pub async fn find(public_id: &str) -> laravel::Result<Option<Post>> {
    Post::first_where(Post::public_id.eq(public_id)).await
}

/// A post of `author`; anybody else's is the same as none, and so is a deleted one.
pub async fn owned(author: u64, public_id: &str) -> laravel::Result<Option<Post>> {
    Ok(owned_or_deleted(author, public_id)
        .await?
        .filter(|post| post.stage != PostStage::Trashed))
}

/// A post of `author`, deleted ones included: only deleting, restoring and purging ask this.
pub async fn owned_or_deleted(author: u64, public_id: &str) -> laravel::Result<Option<Post>> {
    Post::first_where(Post::public_id.eq(public_id) & Post::author_id.eq(author)).await
}

/// The post the author's composer made under its own key.
pub async fn by_client(author: u64, client_id: &str) -> laravel::Result<Option<Post>> {
    Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(client_id)).await
}

/// Moves the post to its next version, unless somebody else did so since `seen`.
pub(crate) async fn advance(post: &mut Post, seen: i64) -> laravel::Result<bool> {
    let taken = update!(
        Post::query()
            .filter(Post::id.eq(post.id))
            .filter(col("posts.version").eq(seen)) {
            version: seen + 1,
        }
    )
    .await?;
    if taken == 0 {
        return Ok(false);
    }
    post.version = seen + 1;

    Ok(true)
}

/// In whose name one may publish. Pages are not built yet, so there is only oneself.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub key: String,
    pub name: String,
    pub avatar_url: Option<String>,
}

pub const PERSON: &str = "person";

pub fn identities(user: &User) -> Vec<Identity> {
    vec![Identity {
        key: PERSON.to_owned(),
        name: user.name.clone(),
        avatar_url: user
            .avatar
            .as_ref()
            .map(|path| format!("{}/{path}", crate::models::AVATAR_PATH)),
    }]
}
