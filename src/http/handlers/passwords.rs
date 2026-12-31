use laravel::auth::{Auth, Passwords};
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;

use crate::domain::login as sign_in;
use crate::domain::notifications::push;
use crate::domain::password_reset;
use crate::domain::passwords::{self, Confirmation, NewPassword, Secret};
use crate::domain::registration::normalize_email;
use crate::http::handlers::auth;
use crate::http::handlers::landing;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[validate(required, email, label = "attribute.email")]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    link: String,
    #[validate(required)]
    token: String,
    #[validate(required, email, label = "attribute.email")]
    email: String,
    #[validate(NewPassword, label = "attribute.password")]
    password: Secret,
    #[validate(Confirmation, label = "attribute.password_confirmation")]
    password_confirmation: Secret,
    policy_version: Option<String>,
}

pub async fn show_forgot_password() -> Page {
    inertia::render("Auth/ForgotPassword", props! {})
}

pub async fn send_reset_link(
    passwords: Passwords<User>,
    Valid(form): Valid<ForgotPassword>,
) -> laravel::Result<Redirect> {
    password_reset::request_link(&passwords, &normalize_email(&form.email)).await?;

    // The same answer whether or not the account exists.
    Ok(Redirect::back().with("status", lang::get!("flash.reset_link_sent")))
}

/// Only reads, so a mail scanner or a preview that opens the link spends nothing.
pub async fn show_reset_password(auth: Auth<User>, Params(token): Params<String>) -> laravel::Result<Response> {
    // The form is for guests. Someone signed in is told so, and keeps the link.
    if let Some(user) = auth.user().await? {
        let page = inertia::render("Auth/ResetSignedIn", props! { "name" => user.name });

        return Ok(page.into_response().with_header("referrer-policy", "same-origin"));
    }

    let link = password_reset::find_link(&token).await?;
    let page = match &link {
        Some(link) if link.is_open() => inertia::render(
            "Auth/ResetPassword",
            props! { "link" => token, "passwordPolicy" => passwords::policy() },
        ),
        _ => inertia::render(
            "Auth/ResetLinkExpired",
            props! { "used" => link.is_some_and(|link| link.used_at.is_some()) },
        ),
    };

    Ok(page.into_response().with_header("referrer-policy", "same-origin"))
}

pub async fn reset_password(passwords: Passwords<User>, request: Request) -> laravel::Result<Redirect> {
    let form: ResetPassword = request.validate().await?;
    let user = password_reset::complete(
        &passwords,
        &form.link,
        &normalize_email(&form.email),
        &form.token,
        &form.password,
    )
    .await?;
    push::detach_others(user.id, None).await?;
    // The mail about the new password covers this browser, so its next sign-in sends no other.
    let device = sign_in::trust_device(
        &user,
        request.cookie(sign_in::DEVICE_COOKIE),
        request.header("user-agent"),
    )
    .await?;

    Ok(redirect!(auth::show_login)
        .with("status", lang::get!("flash.password_reset"))
        .with_cookie(landing::device_cookie(device)))
}
