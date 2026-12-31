use laravel::auth::Auth;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::domain::accounts;
use crate::domain::credentials;
use crate::domain::login as sign_in;
use crate::domain::passwords::hashing::{self, Keep};
use crate::domain::passwords::{self, Confirmation, ExistingPassword, NewPassword, Secret};
use crate::domain::registration::normalize_email;
use crate::domain::security;
use crate::domain::sessions::{self, Reason};
use crate::http::handlers::password_renewal;
use crate::http::handlers::verification_address;
use crate::http::middleware::leaving;
use crate::models::ConsentRecord;
use crate::models::{ChangeStage, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateEmail {
    // Whether it is free is not asked: the answer would tell who has an account.
    #[validate(required, email, max_length(255), label = "attribute.email")]
    email: String,
}

/// The first half of a password change, read on its own: nothing is said about a new password to
/// somebody who has not shown the present one.
#[laravel::input]
#[validate(authenticated)]
pub struct PresentPassword {
    #[validate(ExistingPassword, label = "attribute.current_password")]
    current_password: Secret,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(NewPassword, label = "attribute.new_password")]
    password: Secret,
    #[validate(Confirmation, label = "attribute.password_confirmation")]
    password_confirmation: Secret,
    policy_version: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CurrentPassword {
    #[validate(ExistingPassword, label = "attribute.password")]
    password: Secret,
}

/// What to show of the change history.
#[laravel::query]
pub struct HistoryQuery {
    r#type: Option<String>,
    stage: Option<String>,
    from: Option<String>,
    to: Option<String>,
    zone: Option<String>,
}

impl HistoryQuery {
    fn filters(self) -> credentials::Filters {
        credentials::Filters {
            r#type: self.r#type.unwrap_or_default(),
            stage: self.stage.unwrap_or_default(),
            from: self.from.unwrap_or_default(),
            to: self.to.unwrap_or_default(),
            zone: self.zone.unwrap_or_default(),
        }
    }
}

/// How many changes the filters being chosen would leave.
pub async fn history_count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<HistoryQuery>,
) -> laravel::Result<Json<Value>> {
    let count = credentials::history_count(user.id, &chosen.filters()).await?;

    Ok(Json(json!({ "count": count })))
}

pub async fn security(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<HistoryQuery>,
) -> laravel::Result<Page> {
    let notices = security::recent(user.id).await?;
    // The owner's own receipts: which text was agreed to, in which language, and when.
    let agreements: Vec<Value> = ConsentRecord::query()
        .filter(ConsentRecord::user_id.eq(user.id))
        .order_by(ConsentRecord::id)
        .get()
        .await?
        .iter()
        .map(|record| {
            json!({
                "id": record.id,
                "document": record.document,
                "version": record.version,
                "locale": record.locale,
                "acceptedAt": record.accepted_at.unwrap_or(record.created_at),
            })
        })
        .collect();
    let filters = chosen.filters();
    let history = credentials::history(user.id, &filters).await?;
    let contacts = match user.email_verified_at {
        Some(_) => Some(credentials::contacts_of(user.id).await?),
        None => None,
    };
    let change = credentials::pending(user.id).await?.map(|change| PendingChange {
        id: change.public_id,
        kind: change.kind,
        stage: change.stage,
        new_email: change.new_value,
        expires_at: change.expires_at,
    });

    Ok(inertia::render(
        "Settings/Security",
        props! {
            "passwordPolicy" => passwords::policy(),
            "passwordChangedAt" => user.password_changed_at,
            "notices" => notices,
            "agreements" => agreements,
            "change" => change,
            "contacts" => contacts,
            // Since when the sign-in address has been confirmed.
            "emailVerifiedAt" => user.email_verified_at,
            "history" => history,
            "filters" => filters,
            "frozenUntil" => credentials::frozen_until(&user),
        },
    ))
}

pub async fn update_email(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdateEmail>,
) -> laravel::Result<Redirect> {
    if user.email_verified_at.is_none() {
        return Ok(redirect!(verification_address::edit));
    }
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
    kind: String,
    stage: String,
    new_email: String,
    expires_at: Timestamp,
}

pub async fn update_password(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let present: PresentPassword = request.validate().await?;
    if let Some(refused) = hashing::verify_present(&user, &present.current_password).await? {
        invalid!(current_password => refused.message());
    }
    let form: UpdatePassword = request.validate().await?;
    if passwords::matches_account(form.password.as_str(), &user).await? {
        invalid!(password => lang::get!("password.same_as_login"));
    }

    let session = sessions::current_id(request.session()?);
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    let keep = Keep {
        session: session.as_deref(),
        device: device.as_deref(),
    };
    let Some(user) = hashing::change(&user, &form.password, &keep).await? else {
        invalid!(current_password => lang::get!("credentials.wrong_password"));
    };
    password_renewal::sign_in_again(&auth, &request, &user).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.password_updated")))
}

pub async fn logout_other_sessions(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let form: CurrentPassword = request.validate().await?;
    if let Some(refused) = hashing::verify_present(&user, &form.password).await? {
        invalid!(password => refused.message());
    }
    let session = sessions::current_id(request.session()?);
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    let keep = Keep {
        session: session.as_deref(),
        device: device.as_deref(),
    };
    // A fresh hash of the same password is what ends the remembered browsers too.
    if hashing::rewrite(&user, &form.password, Reason::Others, &keep)
        .await?
        .is_none()
    {
        invalid!(password => lang::get!("credentials.wrong_password"));
    }
    password_renewal::sign_in_again(&auth, &request, &User::find_or_fail(user.id).await?).await?;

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
    Valid(form): Valid<CurrentPassword>,
) -> laravel::Result<Redirect> {
    if let Some(refused) = hashing::verify_present(&user, &form.password).await? {
        invalid!(password => refused.message());
    }
    auth.logout().await?;
    accounts::delete(user).await?;
    leaving(&session);
    inertia.clear_history();

    Ok(Redirect::to("/").with("status", lang::get!("flash.account_deleted")))
}
