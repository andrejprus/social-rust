use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::Timestamp;

use crate::models::User;

/// One browser of an account that may be pushed to. Nothing that addresses it is ever shown,
/// logged or queued.
#[model]
pub struct PushSubscription {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[serde(skip)]
    pub endpoint_hash: String,
    #[serde(skip)]
    pub endpoint: Encrypted<String>,
    #[serde(skip)]
    pub p256dh: Encrypted<String>,
    #[serde(skip)]
    pub auth: Encrypted<String>,
    pub device: String,
    /// `desktop` or `mobile`.
    pub device_class: String,
    pub browser: String,
    pub vibration: String,
    pub last_active_at: Timestamp,
    pub last_success_at: Option<Timestamp>,
    pub expired_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(PushSubscription)]
pub struct PushSubscriptionFactory;

impl PushSubscriptionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PushSubscription> {
        create!(PushSubscription {
            user: User::factory(),
            endpoint_hash: str::random(64),
            endpoint: format!("https://fcm.googleapis.com/fcm/send/{}", str::random(32)),
            p256dh: str::random(87),
            auth: str::random(22),
            device: str::random(40),
            device_class: "desktop",
            browser: "chrome",
            vibration: "none",
            last_active_at: laravel::now(),
        })
    }

    /// One whose push service no longer knows it.
    pub fn expired(self) -> Self {
        self.state(|row, _| row.expired_at(laravel::now()))
    }
}
