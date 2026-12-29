use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Who may see a part of a profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Everyone,
    Members,
    OnlyMe,
}

#[model]
pub struct Profile {
    pub id: u64,
    pub user_id: u64,
    pub handle: String,
    pub bio: Option<String>,
    pub card_audience: Audience,
    pub bio_audience: Audience,
    pub birth_date_audience: Audience,
    pub gender_audience: Audience,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The unfinished questionnaire of a new account.
#[model]
pub struct ProfileDraft {
    pub id: u64,
    pub user_id: u64,
    pub version: i64,
    pub handle: Option<String>,
    pub bio: Option<String>,
    pub card_audience: Audience,
    pub bio_audience: Audience,
    pub birth_date_audience: Audience,
    pub gender_audience: Audience,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct HandleHistory {
    pub id: u64,
    pub user_id: u64,
    pub handle: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ConsentRecord {
    pub id: u64,
    pub user_id: u64,
    pub document: String,
    pub version: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
