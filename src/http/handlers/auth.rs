use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::domain::invitations;
use crate::domain::login as sign_in;
use crate::domain::names;
use crate::domain::notifications::push;
use crate::domain::passwords::{NewPassword, POLICY};
use crate::domain::registration::{self, MinimumAge, NewAccount, VisibleText, mask_email, normalize_email};
use crate::domain::sessions::{self, Reason};
use crate::http::handlers::feed;
use crate::http::handlers::invitation_landing;
use crate::http::handlers::landing;
use crate::http::middleware::leaving;
use crate::models::User;

/// Where the session keeps the masked address a sign-up mail went to.
const SENT_TO: &str = "registration.address";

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
pub async fn show_login(inertia: Inertia) -> Page {
    // Also after a session that ended by itself: its pages are not to be read back.
    inertia.clear_history();
    inertia::render("Auth/Login", props! {})
}

/// The front page: the sign-in screen for guests, the feed for everyone else.
pub async fn root(auth: Auth<User>) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(redirect!(feed::show).into_response());
    }

    Ok(inertia::render("Auth/Login", props! {}).into_response())
}

pub async fn login(auth: Auth<User>, inertia: Inertia, request: Request) -> laravel::Result<Redirect> {
    let form: Login = request.validate().await?;
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    let user = match sign_in::check(&auth, &form.email, &form.password, request.ip(), device.as_deref()).await? {
        Ok(user) => user,
        Err(refusal) => invalid!(email => refusal.message()),
    };
    // An account has one remember token, which the browsers it is remembered on share. It is left
    // as it is, so that signing in here does not forget them.
    auth.login(&user).with_two_factor().remember(form.remember).await?;
    // Pages another account left in this browser's history are not to be read back.
    inertia.clear_history();

    landing::complete(&user, &request).await
}

pub async fn show_register() -> Page {
    inertia::render(
        "Auth/Register",
        props! { "minimumAge" => registration::MINIMUM_AGE, "passwordPolicy" => POLICY },
    )
}

/// Answers the same whether the address is new or taken, so accounts cannot be probed.
pub async fn register(session: Session, Valid(form): Valid<Register>) -> laravel::Result<Redirect> {
    // `required` above guarantees the date.
    let Some(birth_date) = form.birth_date else {
        laravel::abort!(422);
    };
    let email = normalize_email(&form.email);
    let first_name = names::clean(&form.first_name);
    let last_name = names::clean(form.last_name.as_deref().unwrap_or_default());
    let account = NewAccount {
        first_name: &first_name,
        last_name: &last_name,
        email: &email,
        password: &form.password,
        birth_date,
        gender: form.gender.clone(),
        newsletter: form.newsletter,
    };
    // An invitation goes on with the account, whichever browser confirms the address.
    if let Some(user) = registration::sign_up(account).await?
        && let Some((invitation, version)) = invitation_landing::in_session(&session)
    {
        invitations::claim(user.id, invitation, version).await?;
    }

    // Only the masked form, so that the waiting screen still says where to look after a reload.
    session.put(SENT_TO, mask_email(&email));
    Ok(redirect!(check_email))
}

pub async fn check_email(session: Session) -> Page {
    inertia::render("Auth/CheckEmail", props! { "email" => session.get::<String>(SENT_TO) })
}

pub async fn logout(auth: Auth<User>, inertia: Inertia, request: Request) -> laravel::Result<Redirect> {
    if let Some(user) = auth.user().await? {
        sessions::end_current(user.id, request.session()?, Reason::Logout).await?;
        if let Some(device) = request.cookie(sign_in::DEVICE_COOKIE) {
            push::detach_device(user.id, &device).await?;
        }
    }
    // Other browsers stay remembered; "log out other devices" and a new password end them.
    auth.logout_current_device().await?;
    leaving(request.session()?);
    inertia.clear_history();

    Ok(Redirect::to("/").with_header("Clear-Site-Data", "\"cache\""))
}
