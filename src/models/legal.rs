use laravel::model::model;
use laravel::time::Timestamp;

/// One published text of a legal document in one language.
#[model]
pub struct LegalRevision {
    pub id: u64,
    pub document: String,
    pub revision: String,
    pub locale: String,
    pub body: String,
    pub checksum: String,
    pub effective_from: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// News asked for at registration. It becomes a subscription once the address is confirmed.
#[model]
pub struct NewsletterRequest {
    pub id: u64,
    pub user_id: u64,
    pub offer: String,
    pub source: String,
    pub requested_at: Timestamp,
    pub confirmed_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
