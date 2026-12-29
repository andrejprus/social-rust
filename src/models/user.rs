use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken, TwoFactorCredentials};
use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde_json::{Value, json};

pub const AVATAR_DISK: &str = "avatars";
pub const AVATAR_PATH: &str = "/avatars";

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: u64,
    pub first_name: String,
    pub last_name: String,
    pub name: String,
    pub email: String,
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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl User {
    pub fn full_name(first_name: &str, last_name: &str) -> String {
        format!("{first_name} {last_name}")
    }

    /// The fields pages may see about the logged-in user.
    pub fn profile(&self) -> Value {
        json!({
            "id": self.id,
            "firstName": self.first_name,
            "lastName": self.last_name,
            "name": self.name,
            "email": self.email,
            "birthDate": self.birth_date.map(|date| date.to_string()),
            "gender": self.gender,
            "avatarUrl": self.avatar.as_ref().map(|path| format!("{AVATAR_PATH}/{path}")),
            "verified": self.email_verified_at.is_some(),
            "twoFactor": self.two_factor.is_some(),
            "joinedAt": self.created_at.to_string(),
        })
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
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
