use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

use crate::models::User;

/// One event as its recipient is told of it. The words are read from the source each time.
#[model]
pub struct Notification {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub event_key: String,
    pub kind: String,
    pub topic: String,
    pub priority: i64,
    /// It speaks to the recipient: an answer, a mention or a request.
    pub direct: bool,
    pub reason: String,
    pub listed: bool,
    pub actor_id: Option<u64>,
    pub source_type: String,
    pub source_id: u64,
    pub group_key: String,
    pub occurred_at: Timestamp,
    pub seen_at: Option<Timestamp>,
    pub read_at: Option<Timestamp>,
    pub snoozed_until: Option<Timestamp>,
    pub pinned_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,
    pub deadline_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Notification)]
pub struct NotificationFactory;

impl NotificationFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Notification> {
        create!(Notification {
            user: User::factory(),
            event_key: format!("factory:{}", str::random(16)),
            kind: "new_device",
            topic: "security",
            priority: 1,
            direct: false,
            reason: "mandatory",
            listed: true,
            source_type: "security_notice",
            source_id: 1_u64,
            group_key: "security",
            occurred_at: laravel::now(),
        })
    }

    pub fn read(self) -> Self {
        self.state(|row, _| row.seen_at(laravel::now()).read_at(laravel::now()))
    }

    pub fn snoozed(self) -> Self {
        self.state(|row, _| row.snoozed_until(laravel::now() + 24.hours()))
    }

    pub fn pinned(self) -> Self {
        self.state(|row, _| row.pinned_at(laravel::now()))
    }

    pub fn deleted(self) -> Self {
        self.state(|row, _| row.deleted_at(laravel::now()))
    }

    /// Something that has to be answered before a day.
    pub fn actionable(self) -> Self {
        self.state(|row, _| row.direct(true).deadline_at(laravel::now() + 72.hours()))
    }

    pub fn unavailable_source(self) -> Self {
        self.state(|row, _| row.source_type("post").source_id(u64::from(u32::MAX)))
    }
}

/// One sending over one channel.
#[model]
pub struct NotificationDelivery {
    pub id: u64,
    pub notification_id: u64,
    pub user_id: u64,
    pub channel: String,
    pub target: String,
    pub state: String,
    pub priority: i64,
    pub available_at: Timestamp,
    pub attempts: i64,
    pub error_kind: Option<String>,
    pub last_error: Option<String>,
    pub provider_id: Option<String>,
    pub receipt: String,
    pub queued_at: Option<Timestamp>,
    pub sent_at: Option<Timestamp>,
    pub confirmed_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// How one account wants to be told. An account without a row has the defaults.
#[model]
pub struct NotificationSetting {
    pub id: u64,
    pub user_id: u64,
    pub preset: String,
    pub reply_scope: String,
    pub priority_circle: String,
    pub hourly_limit: i64,
    pub timezone: String,
    pub quiet_enabled: bool,
    pub quiet_start: i64,
    pub quiet_end: i64,
    pub weekend_quiet_start: i64,
    pub weekend_quiet_end: i64,
    pub work_enabled: bool,
    pub work_start: i64,
    pub work_end: i64,
    pub work_quiet_start: i64,
    pub work_quiet_end: i64,
    pub close_bypasses_quiet: bool,
    pub active_only: bool,
    pub vacation_until: Option<Date>,
    pub noise_dismissed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct NotificationPreference {
    pub id: u64,
    pub user_id: u64,
    pub topic: String,
    pub in_app: bool,
    pub email: bool,
    pub push_desktop: bool,
    pub push_mobile: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AlertRule {
    pub id: u64,
    pub user_id: u64,
    pub scope: String,
    pub target: String,
    pub effect: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AlertContact {
    pub id: u64,
    pub user_id: u64,
    pub contact_id: u64,
    pub circle: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
