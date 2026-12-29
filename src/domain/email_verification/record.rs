use laravel::model::model;
use laravel::time::Timestamp;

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
    /// Set only for accounts created by registration, which may be purged if never confirmed.
    pub registered_at: Option<Timestamp>,
    pub first_verified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
