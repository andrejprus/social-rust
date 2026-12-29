//! Cards of addresses: what a page says about itself, shared by every post that names it, and
//! how one post shows it.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::Post;

/// Where the description of an address comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LinkStatus {
    /// Nothing was asked of the site.
    #[default]
    Manual,
    Pending,
    Ready,
    Failed,
    /// The site refuses to be described.
    Forbidden,
}

#[model]
pub struct LinkCard {
    pub id: u64,
    /// Digest of the address, one card for each.
    pub url_key: String,
    pub url: String,
    pub final_url: Option<String>,
    /// The address the page says is its own, where it is on the same site.
    pub declared_url: Option<String>,
    pub domain: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub lang: Option<String>,
    pub icon_path: Option<String>,
    pub image_path: Option<String>,
    #[default]
    pub status: LinkStatus,
    pub fetched_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PostLinkCard {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub link_card_id: u64,
    pub title: Option<String>,
    pub description: Option<String>,
    pub enabled: bool,
    /// `wide` or `narrow`.
    pub variant: String,
    /// `below` or `above` the text.
    pub position: String,
    pub cover_path: Option<String>,
    pub cover_alt: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(LinkCard)]
pub struct LinkCardFactory;

impl LinkCardFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<LinkCard> {
        let title: String = fake.sentence();
        create!(LinkCard {
            url_key: laravel::str::random(64),
            url: format!("https://example.com/{}", laravel::str::random(12)),
            domain: "example.com",
            title: Some(title),
            status: LinkStatus::Manual,
        })
    }

    /// A site that could not be reached.
    pub fn failed(self) -> Self {
        self.state(|card, _| card.status(LinkStatus::Failed))
    }
}
