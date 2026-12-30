use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// An account without a row is shown to nobody.
#[model]
pub struct PresenceSetting {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub audience: String,
    pub manual: Option<String>,
    pub manual_reason: Option<String>,
    pub manual_until: Option<Timestamp>,
    #[default]
    pub schedule_enabled: bool,
    pub schedule_days: i64,
    pub schedule_from: i64,
    pub schedule_to: i64,
    pub timezone: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(PresenceSetting)]
pub struct PresenceSettingFactory;

impl PresenceSettingFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PresenceSetting> {
        create!(PresenceSetting {
            user: User::factory(),
            audience: "friends",
            schedule_days: 31,
            schedule_from: 540,
            schedule_to: 1080,
            timezone: "UTC",
        })
    }

    pub fn invisible(self) -> Self {
        self.state(|row, _| row.manual("invisible".to_owned()))
    }
}

#[model]
pub struct PresenceExclusion {
    pub id: u64,
    pub user_id: u64,
    pub excluded_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
