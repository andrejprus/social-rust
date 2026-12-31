use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, ToSpan};

/// A browser an account has signed in from.
#[model]
pub struct LoginDevice {
    pub id: u64,
    pub user_id: u64,
    pub device: String,
    pub user_agent: Option<String>,
    pub signed_in_at: Option<Timestamp>,
    pub remember_revoked_at: Option<Timestamp>,
    /// The sign-in that first brought it; none for one known from before those were recorded,
    /// or trusted without signing in.
    pub first_login_event_id: Option<u64>,
    pub last_seen_at: Option<Timestamp>,
    /// Activity here is left out of the owner's online status.
    #[default]
    pub presence_hidden: bool,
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

/// A completed sign-in, written in the transaction that let it in. It holds nothing that was
/// typed. A return by remember cookie writes none yet.
#[model]
pub struct LoginEvent {
    pub id: u64,
    /// The sending it came from, which lets in once.
    pub attempt_id: String,
    pub user_id: u64,
    pub completed_at: Timestamp,
    /// `password`.
    pub kind: String,
    /// What it let into, as `admission::Scope` names it.
    pub scope: String,
    /// `email` or `handle`, whichever was typed.
    pub identifier_kind: Option<String>,
    pub login_device_id: Option<u64>,
    /// Ties it to the run of failures it ended.
    pub series_mark: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(LoginEvent)]
pub struct LoginEventFactory;

impl LoginEventFactory {
    /// A sign-in by password. Set `user_id` to the account's.
    fn definition(_: &mut Faker) -> impl IntoCreate<LoginEvent> {
        create!(LoginEvent {
            attempt_id: laravel::str::random(43),
            user_id: 0_u64,
            completed_at: laravel::now().timestamp(),
            kind: "password",
            scope: "member",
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

/// One browser session of an account, open or ended.
#[model]
pub struct DeviceSession {
    pub id: u64,
    pub public_id: String,
    pub user_id: u64,
    #[serde(skip)]
    pub device: String,
    pub browser: String,
    pub os: String,
    pub region: Option<String>,
    pub ip_masked: String,
    pub remembered: bool,
    pub pending: bool,
    pub last_active_at: Timestamp,
    pub expires_at: Timestamp,
    pub revoked_at: Option<Timestamp>,
    pub revoked_reason: Option<String>,
    /// The sign-in that made it; none for one restored by a remember cookie or made before.
    pub login_event_id: Option<u64>,
    /// What it reaches, as `admission::Scope` names it.
    pub scope: Option<String>,
    /// The account's when the session began; a session of an older one is over.
    #[serde(skip)]
    #[default]
    pub security_version: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(DeviceSession)]
pub struct DeviceSessionFactory;

impl DeviceSessionFactory {
    /// An open session. Set `user_id` to the account's.
    fn definition(_: &mut Faker) -> impl IntoCreate<DeviceSession> {
        let now = laravel::now().timestamp();
        create!(DeviceSession {
            public_id: laravel::str::random(32),
            user_id: 0_u64,
            device: laravel::str::random(40),
            browser: "firefox",
            os: "linux",
            ip_masked: "203.0.*.*",
            remembered: false,
            pending: false,
            last_active_at: now,
            expires_at: now + (24 * 30).hours(),
        })
    }
}
