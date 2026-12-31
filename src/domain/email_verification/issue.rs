//! One confirmation letter, its delivery and the event of a confirmation.

use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use crate::domain::keyed;
use crate::domain::legal;
use crate::models::User;

/// Delivery states. A letter waiting for a worker.
pub const PENDING: &str = "pending";
/// A worker is talking to the mail server.
pub const SENDING: &str = "sending";
pub const SENT: &str = "sent";
/// Nothing was handed over; the job tries again.
pub const RETRY: &str = "retry";
/// The mail server refused for good.
pub const REFUSED: &str = "refused";
/// The tries ran out.
pub const FAILED: &str = "failed";
/// Whether it left is not known: only the owner asking again sends another.
pub const UNKNOWN: &str = "unknown";
pub const CANCELLED: &str = "cancelled";

/// Why a letter's link stopped counting.
pub const ADDRESS_CHANGED: &str = "address_changed";

/// The kind of an [`AccountEvent`].
pub const EMAIL_VERIFIED: &str = "email_verified";

#[model]
pub struct VerificationIssue {
    pub id: u64,
    /// The `{id}` of the letter's link.
    pub public_id: String,
    pub user_id: u64,
    /// Which of the account's addresses it was made for.
    pub email_version: i64,
    /// A keyed digest of that address.
    pub email_mark: String,
    /// The command that asked for the letter.
    pub request_key: String,
    pub requested_at: Timestamp,
    /// When a worker first prepared the letter; the link's time runs from here.
    pub issued_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub revoked_reason: Option<String>,
    /// Set on the letter that confirmed the address.
    pub used_at: Option<Timestamp>,
    /// The language the letter was asked for in.
    pub locale: Option<String>,
    pub state: String,
    /// Until when the worker that is sending holds it.
    pub claimed_until: Option<Timestamp>,
    pub attempts: i64,
    /// Set while the letter waits for a worker.
    pub queued_at: Option<Timestamp>,
    pub delivered_at: Option<Timestamp>,
    /// What the mail server called the message it accepted.
    pub provider_id: Option<String>,
    pub failed_at: Option<Timestamp>,
    pub failure: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl VerificationIssue {
    /// The `{hash}` of the letter's link, which ties it to the letter and its address.
    pub fn link_hash(&self) -> String {
        legal::checksum(&format!("{}:{}", self.public_id, self.email_mark))[..32].to_owned()
    }

    /// Whether it was made for the address the account has now.
    pub fn fits(&self, user: &User) -> laravel::Result<bool> {
        Ok(self.user_id == user.id
            && self.email_version == user.email_version
            && self.email_mark == address_mark(&user.email_key)?)
    }

    /// Whether it is known not to have reached the mail server, or may not have.
    pub fn is_undelivered(&self) -> bool {
        matches!(self.state.as_str(), FAILED | REFUSED | UNKNOWN)
    }

    /// At the very moment it ends a link no longer counts.
    pub fn delivery(&self) -> Option<&'static str> {
        match self.state.as_str() {
            PENDING | SENDING => Some("queued"),
            RETRY => Some("retrying"),
            SENT => Some("sent"),
            REFUSED => Some("refused"),
            FAILED => Some("failed"),
            UNKNOWN => Some("unknown"),
            _ => None,
        }
    }

    pub fn has_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires| expires <= laravel::now().timestamp())
    }
}

pub fn address_mark(email_key: &str) -> laravel::Result<String> {
    keyed::hex(&format!("verification-address:{email_key}"))
}

#[factory(VerificationIssue)]
pub struct VerificationIssueFactory;

impl VerificationIssueFactory {
    /// A letter that was sent and whose link still works. Set `user_id`, `email_version` and
    /// `email_mark` to the account's.
    fn definition(_fake: &mut Faker) -> impl IntoCreate<VerificationIssue> {
        create!(VerificationIssue {
            public_id: laravel::str::random(32),
            user_id: 0_u64,
            email_version: 1_i64,
            email_mark: "",
            request_key: laravel::str::random(40),
            requested_at: laravel::now().timestamp(),
            issued_at: laravel::now().timestamp(),
            expires_at: laravel::now().plus(1.hour()).timestamp(),
            state: SENT,
            attempts: 1_i64,
            delivered_at: laravel::now().timestamp(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|issue, _| {
            issue
                .requested_at(laravel::now().minus(2.hours()).timestamp())
                .expires_at(laravel::now().minus(1.minute()).timestamp())
        })
    }

    pub fn failed(self) -> Self {
        self.state(|issue, _| {
            issue
                .state(FAILED)
                .delivered_at(None::<Timestamp>)
                .failed_at(laravel::now().timestamp())
                .failure("unavailable")
        })
    }
}

/// What one try to hand a letter to the mail server came to.
#[model]
pub struct VerificationAttempt {
    pub id: u64,
    pub issue_id: u64,
    pub number: i64,
    pub category: String,
    /// The server's reply code; its words are not kept.
    pub code: Option<i64>,
    pub attempted_at: Timestamp,
    pub recorded_at: Timestamp,
    pub retry_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Something that happened to an account, told to the application after it was stored.
#[model]
pub struct AccountEvent {
    pub id: u64,
    pub event_id: String,
    pub kind: String,
    pub user_id: u64,
    pub email_version: i64,
    pub occurred_at: Timestamp,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
