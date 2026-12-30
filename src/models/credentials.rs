use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str;
use laravel::time::{Timestamp, ToSpan};

/// What a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeStage {
    /// The present address has to agree first.
    AwaitOld,
    /// The new address has to prove it is the owner's.
    AwaitNew,
    Completed,
    Cancelled,
    /// The new address could not be taken.
    Failed,
    /// Taken back from the address it left.
    Disputed,
}

impl ChangeStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AwaitOld => "await_old",
            Self::AwaitNew => "await_new",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Disputed => "disputed",
        }
    }

    /// The stages a change can still move from.
    pub const OPEN: [&'static str; 2] = ["await_old", "await_new"];
}

#[model]
pub struct AccountChange {
    pub id: u64,
    /// Names the change in its URL.
    pub public_id: String,
    pub user_id: u64,
    pub kind: String,
    pub stage: String,
    pub old_value: String,
    pub new_value: String,
    pub code_version: i64,
    pub code_sent_at: Timestamp,
    pub sent_version: Option<i64>,
    pub expires_at: Timestamp,
    pub old_confirmed_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub cancelled_at: Option<Timestamp>,
    /// Until when the left address can take the change back, and is kept for the account.
    pub revert_until: Option<Timestamp>,
    pub disputed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(AccountChange)]
pub struct AccountChangeFactory;

/// A change waiting for the present address. Set `user_id` and the addresses.
impl AccountChangeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AccountChange> {
        create!(AccountChange {
            public_id: str::random(32),
            user_id: 0_u64,
            kind: "email",
            stage: ChangeStage::AwaitOld.as_str(),
            old_value: fake.unique().email(),
            new_value: fake.unique().email(),
            code_version: 1_i64,
            code_sent_at: laravel::now(),
            sent_version: Some(1_i64),
            expires_at: laravel::now() + 24.hours(),
        })
    }

    pub fn completed(self) -> Self {
        self.state(|change, _| {
            change
                .stage(ChangeStage::Completed.as_str())
                .old_confirmed_at(laravel::now())
                .completed_at(laravel::now())
                .revert_until(Some(laravel::now() + (7 * 24).hours()))
        })
    }

    pub fn cancelled(self) -> Self {
        self.state(|change, _| {
            change
                .stage(ChangeStage::Cancelled.as_str())
                .cancelled_at(laravel::now())
        })
    }

    pub fn expired(self) -> Self {
        self.state(|change, _| change.expires_at(laravel::now() - 1.minutes()))
    }
}

/// Another way to reach the owner: a backup address or a phone number.
#[model]
pub struct AccountContact {
    pub id: u64,
    pub user_id: u64,
    /// `backup_email` or `phone`.
    pub kind: String,
    #[serde(skip)]
    pub value: String,
    pub verified_at: Option<Timestamp>,
    pub code_version: i64,
    pub code_sent_at: Option<Timestamp>,
    pub sent_version: Option<i64>,
    pub bounced_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub const BACKUP_EMAIL: &str = "backup_email";
pub const PHONE: &str = "phone";

#[factory(AccountContact)]
pub struct AccountContactFactory;

/// A backup address waiting for its code. Set `user_id`.
impl AccountContactFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AccountContact> {
        create!(AccountContact {
            user_id: 0_u64,
            kind: BACKUP_EMAIL,
            value: fake.unique().email(),
            code_version: 1_i64,
            code_sent_at: Some(laravel::now().timestamp()),
            sent_version: Some(1_i64),
        })
    }

    pub fn verified(self) -> Self {
        self.state(|contact, _| contact.verified_at(Some(laravel::now().timestamp())))
    }

    pub fn bounced(self) -> Self {
        self.state(|contact, _| contact.bounced_at(Some(laravel::now().timestamp())))
    }
}
