use laravel::auth::Auth;
use laravel::hash::{self, Password};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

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
use crate::models::ConsentRecord;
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
    #[validate(required, label = "attribute.current_password")]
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
            "passwordPolicy" => POLICY,
            "passwordChangedAt" => user.password_changed_at,
            "notices" => notices,
            "agreements" => agreements,
            "change" => change,
            "contacts" => contacts,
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
    valid: ValidRequest<UpdatePassword>,
) -> laravel::Result<Redirect> {
    let (form, request) = valid.into_parts();
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    if !hash::check(&form.current_password, &user.password).await {
        invalid!(current_password => lang::get!("credentials.wrong_password"));
    }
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
