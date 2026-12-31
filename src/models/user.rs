use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken, TwoFactorCredentials};
use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Changes, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::prelude::Enum;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::domain::registration::normalize_email;

pub const AVATAR_DISK: &str = "avatars";
pub const AVATAR_PATH: &str = "/avatars";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    PendingEmail,
    Active,
}

#[model(hooks)]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: u64,
    pub first_name: String,
    pub last_name: String,
    pub name: String,
    pub email: String,
    /// The one form of the address, which the database keeps to one account.
    #[serde(skip)]
    pub email_key: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    pub birth_date: Option<Date>,
    pub gender: Option<String>,
    pub avatar: Option<String>,
    #[serde(skip)]
    pub two_factor: Option<Encrypted<TwoFactorCredentials>>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub status: AccountStatus,
    pub newsletter: bool,
    pub last_login_at: Option<Timestamp>,
    /// Null until a password is set after this was first recorded.
    pub password_changed_at: Option<Timestamp>,
    /// A temporary block; deleting an account removes it instead.
    pub frozen_until: Option<Timestamp>,
    /// Sign-in works; only what the account is entered with cannot be changed.
    pub credentials_frozen_until: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Whatever writes an address writes its key with it, so no writer can leave them apart.
impl Hooks for User {
    async fn creating(user: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(key) = user.get(User::email).map(|email| normalize_email(email)) {
            user.set(User::email_key, key);
        }

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(User::email) {
            self.email_key = normalize_email(&self.email);
        }

        Ok(())
    }
}

impl User {
    pub fn full_name(first_name: &str, last_name: &str) -> String {
        format!("{first_name} {last_name}").trim().to_owned()
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen().is_some()
    }

    /// Until when the account is frozen, while it is.
    pub fn frozen(&self) -> Option<Timestamp> {
        self.frozen_until.filter(|until| *until > laravel::now().timestamp())
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            first_name: "Test",
            last_name: "Person",
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
            status: AccountStatus::Active,
            newsletter: false,
        })
    }

    pub fn frozen(self) -> Self {
        self.state(|user, _| user.frozen_until(Some(laravel::now().timestamp() + 1.hours())))
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
