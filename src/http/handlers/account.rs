use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use crate::domain::accounts;
use crate::domain::credentials;
use crate::domain::login as sign_in;
use crate::domain::notifications::push;
use crate::domain::password_reset;
use crate::domain::passwords::{self, NewPassword, POLICY};
use crate::domain::registration::normalize_email;
use crate::domain::security;
use crate::domain::sessions::{self, Reason};
use crate::http::middleware::leaving;
use crate::models::{ChangeStage, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateEmail {
    // Whether it is free is not asked: the answer would tell who has an account.
    #[validate(required, email, max_length(255), label = "attribute.email")]
    email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password, label = "attribute.current_password")]
    current_password: Password,
    #[validate(required, NewPassword, label = "attribute.new_password")]
    password: Password,
    #[validate(required, same(password), label = "attribute.password_confirmation")]
    password_confirmation: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CurrentPassword {
    #[validate(required, current_password, label = "attribute.password")]
    password: Password,
}

pub async fn security(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let notices = security::recent(user.id).await?;
    let change = credentials::pending(user.id).await?.map(|change| PendingChange {
        id: change.public_id,
        stage: change.stage,
        new_email: change.new_value,
        expires_at: change.expires_at,
    });

    Ok(inertia::render(
        "Settings/Security",
        props! {
            "passwordPolicy" => POLICY,
            "passwordChangedAt" => user.password_changed_at,
            "notices" => notices,
            "change" => change,
            "frozenUntil" => credentials::frozen_until(&user),
        },
    ))
}

pub async fn update_email(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdateEmail>,
) -> laravel::Result<Redirect> {
    let email = normalize_email(&form.email);
    if email == user.email {
        invalid!(email => lang::get!("credentials.same_address"));
    }
    let change = credentials::start(&user, &email).await?;
    let status = if change.stage == ChangeStage::AwaitOld.as_str() {
        lang::get!("credentials.started_old")
    } else {
        lang::get!("credentials.started_new")
    };

    Ok(Redirect::back().with("status", status))
}

/// The change in progress as its owner reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PendingChange {
    id: String,
    stage: String,
    new_email: String,
    expires_at: Timestamp,
}

pub async fn update_password(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let form: UpdatePassword = request.validate().await?;
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    if passwords::matches_account(form.password.as_str(), &user).await? {
        invalid!(password => lang::get!("password.same_as_login"));
    }

    password_reset::cancel_open(user.id).await?;
    auth.update_password(&form.password).await?;
    update!(
        User::query().filter(User::id.eq(user.id)) {
            password_changed_at: Some(laravel::now().timestamp()),
        }
    )
    .await?;
    let current = sessions::current_id(request.session()?);
    sessions::end_others(user.id, current.as_deref(), Reason::PasswordChanged).await?;
    push::detach_others(user.id, device.as_deref()).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.password_updated")))
}

pub async fn logout_other_sessions(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let form: CurrentPassword = request.validate().await?;
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    auth.logout_other_devices(&form.password).await?;
    let current = sessions::current_id(request.session()?);
    sessions::end_others(user.id, current.as_deref(), Reason::Others).await?;
    push::detach_others(user.id, device.as_deref()).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.other_sessions_logged_out")))
}

pub async fn confirm_deletion() -> Page {
    inertia::render("Settings/DeleteAccount", props! {})
}

pub async fn destroy(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    session: Session,
    _form: Valid<CurrentPassword>,
) -> laravel::Result<Redirect> {
    auth.logout().await?;
    accounts::delete(user).await?;
    leaving(&session);
    inertia.clear_history();

    Ok(Redirect::to("/").with("status", lang::get!("flash.account_deleted")))
}
