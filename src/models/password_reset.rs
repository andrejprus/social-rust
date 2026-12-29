use laravel::model::model;
use laravel::time::Timestamp;

/// One issued reset link. The secret token is not kept here: the framework holds its keyed hash.
#[model]
pub struct PasswordReset {
    pub id: u64,
    /// Names the link in its URL path. It grants nothing without the token.
    pub public_id: String,
    pub user_id: u64,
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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
