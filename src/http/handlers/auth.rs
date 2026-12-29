use laravel::auth::events::Registered;
use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::mail::{self, Message};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};

use crate::domain::login as sign_in;
use crate::domain::passwords::{NewPassword, POLICY};
use crate::domain::registration::{self, MinimumAge, NewAccount, VisibleText, mask_email, normalize_email};
use crate::http::handlers::pages;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    /// An email address or a handle; the field keeps its name for password managers.
    #[validate(required, max_length(255), label = "attribute.login")]
    email: String,
    #[validate(required, label = "attribute.password")]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(100), VisibleText, label = "attribute.first_name")]
    first_name: String,
    #[validate(max_length(100), VisibleText, label = "attribute.last_name")]
    last_name: Option<String>,
    #[validate(required, email, max_length(255), label = "attribute.email")]
    email: String,
    #[validate(required, NewPassword, label = "attribute.password")]
    password: Password,
    #[validate(required, same(password), label = "attribute.password_confirmation")]
    password_confirmation: Password,
    #[validate(required, before_today, MinimumAge, label = "attribute.birth_date")]
    birth_date: Option<Date>,
    #[validate(one_of(["female", "male", "custom"]), label = "attribute.gender")]
    gender: Option<String>,
    #[validate(accepted, label = "attribute.terms")]
    #[serde(default)]
    terms: bool,
    #[serde(default)]
    newsletter: bool,
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Auth/Login", props! {})
}

/// The front page: the sign-in screen for guests, the feed for everyone else.
pub async fn root(auth: Auth<User>) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(redirect!(pages::feed).into_response());
    }

    Ok(inertia::render("Auth/Login", props! {}).into_response())
}

pub async fn login(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    let form: Login = request.validate().await?;
    let mut user = match sign_in::check(&auth, &form.email, &form.password, request.ip()).await? {
        Ok(user) => user,
        Err(refusal) => invalid!(email => refusal.message()),
    };
    if form.remember {
        sign_in::retire_remember_token(&mut user).await?;
    }
    auth.login(&user).with_two_factor().remember(form.remember).await?;

    sign_in::complete(&user, &request).await
}

pub async fn show_register() -> Page {
    inertia::render(
        "Auth/Register",
        props! { "minimumAge" => registration::MINIMUM_AGE, "passwordPolicy" => POLICY },
    )
}

/// Answers the same whether the address is new or taken, so accounts cannot be probed.
pub async fn register(
    verification: EmailVerification<User>,
    Valid(form): Valid<Register>,
) -> laravel::Result<Redirect> {
    // `required` above guarantees the date.
    let Some(birth_date) = form.birth_date else {
        laravel::abort!(422);
    };
    let email = normalize_email(&form.email);
    let account = NewAccount {
        first_name: &form.first_name,
        last_name: form.last_name.as_deref().unwrap_or_default(),
        email: &email,
        password: &form.password,
        birth_date,
        gender: form.gender.clone(),
        newsletter: form.newsletter,
    };
    match registration::register(account).await {
        Ok(user) => {
            laravel::event::dispatch(Registered { user: user.clone() }).await?;
            verification.send_link(&user).await?;
        }
        Err(error) if db::is_unique_violation(&error) => {
            let text = lang::get!("mail.account_exists_text", url = laravel::url::to("/login"));
            mail::to(email.as_str())
                .send(
                    Message::new()
                        .subject(lang::get!("mail.account_exists_subject"))
                        .text(text),
                )
                .await?;
        }
        Err(error) => return Err(error),
    }

    let status = lang::get!("flash.registration_sent", email = mask_email(&email));
    Ok(redirect!(check_email).with("status", status))
}

pub async fn check_email() -> Page {
    inertia::render("Auth/CheckEmail", props! {})
}

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/").with_header("Clear-Site-Data", "\"cache\""))
}
