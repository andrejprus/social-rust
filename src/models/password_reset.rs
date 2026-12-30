use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::{Timestamp, ToSpan};

use crate::models::User;

/// One issued reset link. The secret token is not kept here: the framework holds its keyed hash.
#[model]
pub struct PasswordReset {
    pub id: u64,
    /// Names the link in its URL path. It grants nothing without the token.
    pub public_id: String,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub expires_at: Timestamp,
    pub sent_at: Option<Timestamp>,
    pub used_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A plea from someone who can no longer read the mail of their account. A person reads it;
/// nothing here changes the account.
#[model]
pub struct RecoveryRequest {
    pub id: u64,
    pub account_email: String,
    pub contact_email: String,
    pub details: String,
    /// Unset while the request is open.
    pub handled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(PasswordReset)]
pub struct PasswordResetFactory;

/// A link that was mailed and can still be used, unless a state below says otherwise.
impl PasswordResetFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PasswordReset> {
        create!(PasswordReset {
            public_id: str::random(32),
            user: User::factory(),
            expires_at: laravel::now() + 30.minutes(),
            sent_at: laravel::now(),
        })
    }

    pub fn unsent(self) -> Self {
        self.state(|reset, _| reset.sent_at(None::<Timestamp>))
    }

    pub fn used(self) -> Self {
        self.state(|reset, _| reset.used_at(laravel::now()))
    }

    pub fn expired(self) -> Self {
        self.state(|reset, _| reset.expires_at(laravel::now() - 1.minutes()))
    }

    /// Replaced by a newer link.
    pub fn replaced(self) -> Self {
        self.state(|reset, _| reset.cancelled_at(laravel::now()))
    }
}

#[factory(RecoveryRequest)]
pub struct RecoveryRequestFactory;

impl RecoveryRequestFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<RecoveryRequest> {
        create!(RecoveryRequest {
            account_email: fake.unique().email(),
            contact_email: fake.unique().email(),
            details: "My old mail provider closed.",
        })
    }

    pub fn handled(self) -> Self {
        self.state(|request, _| request.handled_at(laravel::now()))
    }
}
