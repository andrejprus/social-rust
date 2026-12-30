use laravel::model::{Faker, IntoCreate, create, factory, model};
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

#[factory(LoginDevice)]
pub struct LoginDeviceFactory;

impl LoginDeviceFactory {
    /// Set `user_id` to the account's.
    fn definition(fake: &mut Faker) -> impl IntoCreate<LoginDevice> {
        create!(LoginDevice {
            user_id: 0_u64,
            device: laravel::str::random(40),
            user_agent: Some(fake.name()),
        })
    }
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

#[factory(SecurityNotice)]
pub struct SecurityNoticeFactory;

impl SecurityNoticeFactory {
    /// A sign-in from a new browser. Set `user_id` to the account's.
    fn definition(fake: &mut Faker) -> impl IntoCreate<SecurityNotice> {
        create!(SecurityNotice {
            user_id: 0_u64,
            kind: "new_device",
            user_agent: Some(fake.name()),
        })
    }
}
