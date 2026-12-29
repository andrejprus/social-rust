use laravel::auth::events::Registered;
use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::domain::passwords::{NewPassword, POLICY};
use crate::http::handlers::{pages, verification};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email, label = "attribute.email")]
    email: String,
    #[validate(required, label = "attribute.password")]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(100), label = "attribute.first_name")]
    first_name: String,
    #[validate(required, max_length(100), label = "attribute.last_name")]
    last_name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email), label = "attribute.email")]
    email: String,
    #[validate(required, NewPassword, label = "attribute.password")]
    password: Password,
    #[validate(required, same(password), label = "attribute.password_confirmation")]
    password_confirmation: Password,
    #[validate(before_today, label = "attribute.birth_date")]
    birth_date: Option<Date>,
    #[validate(one_of(["female", "male", "custom"]), label = "attribute.gender")]
    gender: Option<String>,
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", props! {})
}

/// The front page: the sign-in screen for guests, the feed for everyone else.
pub async fn root(auth: Auth<User>) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(redirect!(pages::home).into_response());
    }

    Ok(inertia::render("Auth/Login", props! {}).into_response())
}

pub async fn login(auth: Auth<User>, form: Valid<Login>) -> laravel::Result<Redirect> {
    auth.attempt(&form.email, &form.password)
        .remember(form.remember)
        .await?;

    Ok(Redirect::intended(pages::home, ()))
}

pub async fn show_register() -> Page {
    inertia::render("Auth/Register", props! { "passwordPolicy" => POLICY })
}

pub async fn register(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<Register>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        first_name: &form.first_name,
        last_name: &form.last_name,
        name: User::full_name(&form.first_name, &form.last_name),
        email: &form.email,
        password: &form.password,
        birth_date: form.birth_date,
        gender: form.gender.clone(),
    })
    .await?;

    laravel::event::dispatch(Registered { user: user.clone() }).await?;
    auth.login(&user).await?;
    verification.send_link(&user).await?;

    Ok(redirect!(verification::notice))
}

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/"))
}
