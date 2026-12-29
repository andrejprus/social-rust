use laravel::model::model;
use laravel::time::Timestamp;

/// A browser an account has signed in from.
#[model]
pub struct LoginDevice {
    pub id: u64,
    pub user_id: u64,
    pub device: String,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Something the owner was told about the safety of their account.
#[model]
pub struct SecurityNotice {
    pub id: u64,
    pub user_id: u64,
    pub kind: String,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
