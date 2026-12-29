use laravel::model::model;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

/// Who may see something. Stored as text: a value this version does not know allows nobody.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Everyone,
    Members,
    /// Confirmed friends, both ways. Following somebody is not enough.
    Friends,
    /// Friends the owner has pinned as close ones.
    Close,
    /// Only the people and lists named on the rule.
    Custom,
    OnlyMe,
}

impl Audience {
    pub fn parse(stored: &str) -> Option<Self> {
        match stored {
            "everyone" => Some(Self::Everyone),
            "members" => Some(Self::Members),
            "friends" => Some(Self::Friends),
            "close" => Some(Self::Close),
            "custom" => Some(Self::Custom),
            "only_me" => Some(Self::OnlyMe),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::Members => "members",
            Self::Friends => "friends",
            Self::Close => "close",
            Self::Custom => "custom",
            Self::OnlyMe => "only_me",
        }
    }
}

/// The audiences a person can choose for a part of their profile today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OfferedAudience {
    Everyone,
    Members,
    Friends,
    OnlyMe,
}

impl OfferedAudience {
    /// How a stored value is shown in a form: anything not offered reads as the closed choice.
    pub fn shown(stored: &str) -> Self {
        match Audience::parse(stored) {
            Some(Audience::Everyone) => Self::Everyone,
            Some(Audience::Members) => Self::Members,
            Some(Audience::Friends) => Self::Friends,
            _ => Self::OnlyMe,
        }
    }
}

impl From<OfferedAudience> for Audience {
    fn from(offered: OfferedAudience) -> Self {
        match offered {
            OfferedAudience::Everyone => Self::Everyone,
            OfferedAudience::Members => Self::Members,
            OfferedAudience::Friends => Self::Friends,
            OfferedAudience::OnlyMe => Self::OnlyMe,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NameOrder {
    GivenFirst,
    FamilyFirst,
}

#[model]
pub struct Profile {
    pub id: u64,
    pub user_id: u64,
    pub handle: String,
    pub handle_display: Option<String>,
    pub latin_name: Option<String>,
    pub pronunciation: Option<String>,
    pub name_order: Option<NameOrder>,
    pub bio: Option<String>,
    pub card_audience: String,
    pub bio_audience: String,
    pub birth_date_audience: String,
    pub gender_audience: String,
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
    pub card_audience: String,
    pub bio_audience: String,
    pub birth_date_audience: String,
    pub gender_audience: String,
    /// Where the person is; `None` is the first step.
    pub step: Option<Step>,
    /// `None` keeps the name given at registration.
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub privacy_reviewed_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub interests_chosen_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The steps of the questionnaire, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    #[default]
    Basics,
    About,
    Privacy,
    Summary,
}

#[model]
pub struct UserInterest {
    pub id: u64,
    pub user_id: u64,
    pub interest: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct HandleHistory {
    pub id: u64,
    pub user_id: u64,
    pub handle: String,
    /// Nobody else may take the handle before this; `None` means never.
    pub reserved_until: Option<Timestamp>,
    pub redirect_until: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A handle kept back after its account was deleted.
#[model]
pub struct HandleHold {
    pub id: u64,
    pub handle: String,
    pub reserved_until: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Someone's claim to a handle another account holds. People decide it, never the site.
#[model]
pub struct HandleDispute {
    pub id: u64,
    pub user_id: u64,
    pub handle: String,
    pub brand: String,
    pub details: String,
    #[default]
    pub status: String,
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
