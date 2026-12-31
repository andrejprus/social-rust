use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

/// The state of one account's address confirmation.
#[model]
pub struct EmailVerification {
    pub id: u64,
    pub user_id: u64,
    /// The address the current links were made for.
    pub email: String,
    /// The `{hash}` of the current links. A new one voids every earlier link.
    pub nonce: String,
    pub sent_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub failed_at: Option<Timestamp>,
    pub failure: Option<String>,
    /// Set while an email waits for the worker.
    pub queued_at: Option<Timestamp>,
    /// When the last email left.
    pub delivered_at: Option<Timestamp>,
    /// Set only for accounts created by registration, which may be purged if never confirmed.
    pub registered_at: Option<Timestamp>,
    pub first_verified_at: Option<Timestamp>,
    /// The language the link was asked for in.
    pub locale: Option<String>,
    /// Where the delivery stands; see `delivery`.
    pub state: Option<String>,
    /// Until when the worker that is sending holds it.
    pub claimed_until: Option<Timestamp>,
    pub attempts: i64,
    /// What the mail server called the last message it accepted.
    pub provider_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(EmailVerification)]
pub struct EmailVerificationFactory;

impl EmailVerificationFactory {
    /// A link waiting to be opened. Set `user_id` and `email` to the account's.
    fn definition(fake: &mut Faker) -> impl IntoCreate<EmailVerification> {
        create!(EmailVerification {
            user_id: 0_u64,
            email: fake.unique().email(),
            nonce: laravel::str::random(40),
            attempts: 0_i64,
            sent_at: laravel::now().timestamp(),
            expires_at: laravel::now().plus(1.hour()).timestamp(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|record, _| record.expires_at(laravel::now().minus(1.minute()).timestamp()))
    }

    pub fn failed(self) -> Self {
        self.state(|record, _| {
            record
                .failed_at(laravel::now().timestamp())
                .failure("Connection refused")
        })
    }
}
