use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::Dates;
use laravel::str;
use laravel::time::{Timestamp, ToSpan};

use crate::models::User;

/// An invitation of one member. `channel` is `email`, `link` or `domain`.
#[model]
pub struct Invitation {
    pub id: u64,
    pub sender_id: u64,
    #[belongs_to]
    pub sender: BelongsTo<User>,
    pub channel: String,
    pub recipient_email: Option<String>,
    pub domain: Option<String>,
    pub locale: String,
    pub greeting: Option<String>,
    pub target_post_id: Option<u64>,
    #[serde(skip)]
    pub code_hash: String,
    #[default]
    pub code_version: i64,
    #[default]
    pub max_uses: i64,
    #[default]
    pub uses: i64,
    pub valid_days: i64,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
    #[default]
    pub declined_version: i64,
    #[default]
    pub send_seq: i64,
    #[default]
    pub sent_seq: i64,
    pub sent_at: Option<Timestamp>,
    pub reminded_at: Option<Timestamp>,
    #[default]
    pub opens: i64,
    pub renewal_asked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Invitation)]
pub struct InvitationFactory;

impl InvitationFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Invitation> {
        create!(Invitation {
            sender: User::factory(),
            channel: "link",
            locale: "en",
            code_hash: str::random(64),
            code_version: 1,
            max_uses: 1,
            valid_days: 7,
            expires_at: laravel::now().plus(7.days()).timestamp(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|row, _| row.expires_at(laravel::now().minus(1.days()).timestamp()))
    }

    pub fn revoked(self) -> Self {
        self.state(|row, _| row.revoked_at(laravel::now()))
    }
}

#[model]
pub struct InvitationUse {
    pub id: u64,
    pub invitation_id: u64,
    pub user_id: u64,
    #[default]
    pub contact_consent: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct InvitationClaim {
    pub id: u64,
    pub user_id: u64,
    pub invitation_id: u64,
    pub code_version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct InvitationOptOut {
    pub id: u64,
    pub address_hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
