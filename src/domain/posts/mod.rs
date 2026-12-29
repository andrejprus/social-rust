//! Posts: what a member publishes, who may read it and how it is shown.

pub mod audience;
pub mod bulk;
pub mod content;
pub mod jobs;
pub mod list;
pub mod preview;
pub mod share;
pub mod view;
pub mod write;

use crate::models::{Post, User};

/// The languages a post can be marked with. Their names are the `language.<code>` strings.
pub const LANGUAGES: [&str; 10] = ["en", "lt", "lv", "et", "pl", "de", "fr", "es", "ru", "uk"];

pub async fn find(public_id: &str) -> laravel::Result<Option<Post>> {
    Post::first_where(Post::public_id.eq(public_id)).await
}

/// A post of `author`; anybody else's is the same as none.
pub async fn owned(author: u64, public_id: &str) -> laravel::Result<Option<Post>> {
    Post::first_where(Post::public_id.eq(public_id) & Post::author_id.eq(author)).await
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
