use crate::config::registration::RegistrationConfig;
use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use laravel::validation::invalid;

use crate::domain::invitations;
use crate::domain::login as sign_in;
use crate::domain::notifications::push;
use crate::domain::passwords::{NewPassword, POLICY};
use crate::domain::registration::{
    self, BirthDate, DisplayName, DisplayNameRule, EmailAddress, EmailError, EmailRule, NewAccount, mask_email,
};
use crate::domain::sessions::{self, Reason};
use crate::http::handlers::feed;
use crate::http::handlers::invitation_landing;
use crate::http::handlers::landing;
use crate::http::handlers::raw_input;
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
    #[validate(required, DisplayNameRule, label = "attribute.display_name")]
    display_name: String,
    #[validate(required, EmailRule, label = "attribute.email")]
    email: String,
    #[validate(required, NewPassword, label = "attribute.password")]
    password: Password,
    #[validate(required, same(password), label = "attribute.password_confirmation")]
    password_confirmation: Password,
    #[validate(required, BirthDate, label = "attribute.birth_date")]
    birth_date: Option<String>,
    #[validate(accepted, label = "attribute.terms")]
    #[serde(default)]
    terms: bool,
    #[serde(default)]
    newsletter: bool,
}

/// The fields two values of which would leave it unclear what was meant.
const ONCE: [&str; 6] = [
    "display_name",
    "email",
    "password",
    "password_confirmation",
    "birth_date",
    "terms",
];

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

#[laravel::query]
pub struct SignUpQuery {
    /// Where to go once the account is in, if it is an address of this application.
    #[serde(rename = "return")]
    back: Option<String>,
}

pub async fn show_register(
    Query(query): Query<SignUpQuery>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    if let Some(path) = query
        .back
        .and_then(|back| crate::domain::login::internal_path(&back, &request.origin()))
    {
        session.put("url.intended", path);
    }
    let config = laravel::config();
    let config = config.section::<RegistrationConfig>();
    let rule = registration::age_rule();

    Ok(unkept(inertia::render(
        "Auth/Register",
        props! {
            "closed" => (!config.open).then(|| closed_reason(config)),
            // Absent when the rule is missing: the form is then not offered at all.
            "age" => rule.as_ref().map(|rule| serde_json::json!({
                "minimum": rule.minimum,
                "latest": rule.latest_birth_date(rule.today()).to_string(),
                "version": rule.version(),
                "zone": rule.zone_name,
                "leapDay": if rule.leap_day_is_march_first { "march" } else { "february" },
            })),
            "passwordPolicy" => POLICY,
        },
    )))
}

fn closed_reason(config: &RegistrationConfig) -> String {
    config
        .closed_reason
        .clone()
        .unwrap_or_else(|| lang::get!("registration.closed"))
}

/// A sign-up screen holds personal words: kept by no cache and listed by no search engine.
fn unkept(page: impl IntoResponse) -> Response {
    page.into_response()
        .with_header("cache-control", "private, no-store")
        .with_header("x-robots-tag", "noindex")
}

/// Answers the same whether the address is new or taken, so accounts cannot be probed.
pub async fn register(session: Session, request: Request) -> laravel::Result<Redirect> {
    // Said before the fields are looked at: a closed door needs no corrections.
    let config = laravel::config();
    let config = config.section::<RegistrationConfig>();
    if !config.open {
        invalid!(registration => closed_reason(config));
    }
    if registration::age_rule().is_none() {
        invalid!(registration => lang::get!("registration.unavailable"));
    }
    let form: Register = request.validate().await?;
    let sent = raw_input::fields(&request);
    if let Some(repeated) = ONCE
        .into_iter()
        .find(|field| sent.iter().filter(|(name, _)| name == field).count() > 1)
    {
        let mut errors = InvalidInput::new();
        errors.add(repeated, lang::get!("registration.repeated_field"));
        return Err(errors.into());
    }
    // Trimming has already dropped a line break at either end of the address.
    if sent.iter().any(|(name, value)| {
        name == "email" && value.as_deref().is_some_and(|value| value.contains(['\r', '\n', '\0']))
    }) {
        invalid!(email => EmailError::Format.message());
    }
    // The rules above guarantee all three.
    let (Ok(email), Ok(display_name), Some(Ok(birth_date))) = (
        EmailAddress::parse(&form.email),
        DisplayName::parse(&form.display_name),
        form.birth_date.as_deref().map(registration::check_birth_date),
    ) else {
        laravel::abort!(422);
    };
    let email = email.to_string();
    let account = NewAccount {
        display_name: &display_name,
        email: &email,
        password: &form.password,
        birth_date,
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

pub async fn check_email(session: Session) -> Response {
    unkept(inertia::render(
        "Auth/CheckEmail",
        props! { "email" => session.get::<String>(SENT_TO) },
    ))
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
