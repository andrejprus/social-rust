use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use crate::models::User;

/// The privacy switches of one account. An account without a row has the defaults.
#[model]
pub struct PrivacySetting {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// People who are not friends see the name, handle and photo only.
    #[default]
    pub limited_mode: bool,
    #[default]
    pub friend_list_mutual_only: bool,
    #[default]
    pub tag_review: bool,
    #[default]
    pub discoverable_by_email: bool,
    /// Phone numbers are not collected, so this stays off.
    #[default]
    pub discoverable_by_phone: bool,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}

/// Who may do `ability` to one subject. Text columns, so that a value this version does not
/// know is refused instead of failing the request.
#[model]
pub struct AudienceRule {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub subject_type: String,
    #[default]
    pub subject_id: u64,
    pub ability: String,
    pub audience: String,
    /// The group whose members it is limited to; 0 for none.
    #[default]
    pub group_id: u64,
    #[default]
    pub shareable: bool,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}

/// One person let in or kept out of one subject of `user_id`.
#[model]
pub struct AudienceMemberEntry {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub member_id: u64,
    #[belongs_to]
    pub member: BelongsTo<User>,
    pub subject_type: String,
    #[default]
    pub subject_id: u64,
    pub ability: String,
    pub effect: String,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}

/// One circle let in or kept out of one subject of `user_id`.
#[model]
pub struct AudienceListEntry {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub list_id: u64,
    pub subject_type: String,
    #[default]
    pub subject_id: u64,
    pub ability: String,
    pub effect: String,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}

#[factory(PrivacySetting)]
pub struct PrivacySettingFactory;

impl PrivacySettingFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PrivacySetting> {
        create!(PrivacySetting {
            user: User::factory(),
            limited_mode: false,
            friend_list_mutual_only: true,
            tag_review: true,
            discoverable_by_email: false,
            discoverable_by_phone: false,
        })
    }

    pub fn limited(self) -> Self {
        self.state(|settings, _| settings.limited_mode(true))
    }
}

#[factory(AudienceRule)]
pub struct AudienceRuleFactory;

/// The default for new posts.
impl AudienceRuleFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<AudienceRule> {
        create!(AudienceRule {
            user: User::factory(),
            subject_type: "default_post",
            ability: "view",
            audience: "friends",
        })
    }

    pub fn custom(self) -> Self {
        self.state(|rule, _| rule.audience("custom"))
    }

    /// A value no version of the site understands.
    pub fn unknown(self) -> Self {
        self.state(|rule, _| rule.audience("retired_audience"))
    }
}

#[factory(AudienceMemberEntry)]
pub struct AudienceMemberEntryFactory;

/// Lets one person in, unless a state says otherwise.
impl AudienceMemberEntryFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<AudienceMemberEntry> {
        create!(AudienceMemberEntry {
            user: User::factory(),
            member: User::factory(),
            subject_type: "profile_bio",
            ability: "view",
            effect: "allow",
        })
    }

    pub fn deny(self) -> Self {
        self.state(|entry, _| entry.effect("deny"))
    }

    pub fn unknown(self) -> Self {
        self.state(|entry, _| entry.effect("retired_effect"))
    }
}

/// Where a change of older posts stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum BulkStatus {
    #[default]
    Queued,
    Running,
    Done,
    /// Gave up after its retries; the author can ask again.
    Failed,
}

/// Narrowing the audience of the posts published before a moment, worked through in batches.
#[model]
pub struct PrivacyBulkChange {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub audience: String,
    pub before_at: laravel::time::Timestamp,
    /// Posts made after the request are never touched.
    pub max_post_id: u64,
    #[default]
    pub cursor: u64,
    #[default]
    pub matched: i64,
    #[default]
    pub changed: i64,
    pub status: BulkStatus,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}
