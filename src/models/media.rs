use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// The private disk every uploaded picture is kept on; a handler serves each after a check.
pub const MEDIA_DISK: &str = "media";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MediaStatus {
    #[default]
    Processing,
    Ready,
}

/// A picture that was decoded and written again, so that nothing but its pixels remains.
#[model]
pub struct MediaAsset {
    pub id: u64,
    pub public_id: String,
    pub owner_id: u64,
    #[belongs_to]
    pub owner: BelongsTo<User>,
    pub path: String,
    pub mime: String,
    pub width: i64,
    pub height: i64,
    pub bytes: i64,
    pub status: MediaStatus,
    /// Since when no post's blocks have named it; empty while one does.
    pub loose_since: Option<Timestamp>,
    /// Digest of the stored file: the same picture uploaded twice has the same one.
    pub content_hash: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(MediaAsset)]
pub struct MediaAssetFactory;

impl MediaAssetFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<MediaAsset> {
        let public_id = laravel::str::random(24);
        create!(MediaAsset {
            owner: User::factory(),
            path: format!("{public_id}.png"),
            public_id: public_id,
            mime: "image/png",
            width: 640_i64,
            height: 480_i64,
            bytes: 2048_i64,
            status: MediaStatus::Ready,
        })
    }

    pub fn processing(self) -> Self {
        self.state(|asset, _| asset.status(MediaStatus::Processing))
    }
}
