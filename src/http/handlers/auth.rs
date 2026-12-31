use crate::config::registration::RegistrationConfig;
use laravel::auth::{Auth, TwoFactorRequired};
use laravel::inertia::{self, Inertia, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::InvalidInput;
use laravel::validation::invalid;
use serde_json::json;

use crate::domain::email_verification;
use crate::domain::legal;
use crate::domain::login::completion::{self, Denied, Pending, Proof};
use crate::domain::login::flow::{self, Claim, Outcome};
use crate::domain::login::limits;
use crate::domain::login::{self as sign_in, LoginIdentifier};
use crate::domain::notifications::push;
use crate::domain::passwords::{self, Confirmation, ExistingPassword, NewPassword, Secret, hashing};
use crate::domain::registration::{
    self, Attached, BirthDate, DisplayName, DisplayNameRule, EmailAddress, EmailError, EmailRule, NewAccount,
    normalize_email, receipt,
};
use crate::domain::sessions::{self, Reason};
use crate::http::handlers::feed;
use crate::http::handlers::invitation_landing;
use crate::http::handlers::landing;
use crate::http::handlers::raw_input;
use crate::http::handlers::verification_link;
use crate::http::middleware::{leaving, stale_session};
use crate::models::User;

/// Sendings of the sign-up form for one address within an hour, whether it is taken or not.
const ADDRESS_ATTEMPTS_PER_HOUR: u32 = 5;
/// Where the framework keeps a second factor that was asked for and not yet given.
const TWO_FACTOR_CHALLENGE: &str = "auth.two_factor_challenge";
/// Flashed with a refusal for coming too often: when the next sending may be made.
const PAUSED_UNTIL: &str = "login_paused_until";

/// The pause still to be waited out, counted when the page is made so that the way to it is not.
fn pause(session: &Session) -> Option<serde_json::Value> {
    let until = session.get::<i64>(PAUSED_UNTIL)?;
    let seconds = until - laravel::now().timestamp().as_second();

    (seconds > 0).then(|| json!({ "until": until, "seconds": seconds }))
}

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    /// An email address or a handle; the field keeps its name for password managers.
    #[validate(required, max_length(255), label = "attribute.login")]
    email: String,
    #[validate(ExistingPassword, label = "attribute.password")]
    password: Secret,
}

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, DisplayNameRule, label = "attribute.display_name")]
    display_name: String,
    #[validate(required, EmailRule, label = "attribute.email")]
    email: String,
    #[validate(NewPassword, label = "attribute.password")]
    password: Secret,
    #[validate(Confirmation, label = "attribute.password_confirmation")]
    password_confirmation: Secret,
    /// Which policy the page showed, to say that it changed rather than only refuse.
    policy_version: Option<String>,
    #[validate(required, BirthDate, label = "attribute.birth_date")]
    birth_date: Option<String>,
    #[validate(accepted, label = "attribute.terms")]
    #[serde(default)]
    terms_accepted: bool,
    /// The revision that was on the screen, and the language it was read in.
    #[validate(required)]
    terms_version: String,
    #[validate(required)]
    terms_locale: String,
    /// The offer of news that was on the screen.
    marketing_offer: Option<String>,
    /// Names this sending, so that repeating it after a lost answer makes nothing anew.
    #[validate(max_length(64))]
    registration_attempt_id: Option<String>,
}

/// The fields two values of which would leave it unclear what was meant.
const ONCE: [&str; 7] = [
    "display_name",
    "email",
    "password",
    "password_confirmation",
    "birth_date",
    "terms_accepted",
    "terms_version",
];

#[laravel::auth::page(login)]
pub async fn show_login(inertia: Inertia, session: Session) -> laravel::Result<Response> {
    // Also after a session that ended by itself: its pages are not to be read back.
    inertia.clear_history();
    // Said only while signing in still leads back to the confirmation it was opened for.
    let verifying = session
        .get::<String>(verification_link::SIGNING_IN)
        .filter(|flow| session.get::<String>(landing::INTENDED) == Some(verification_link::page_of(flow)));

    Ok(sign_in_page(props! {
        "verifying" => verifying,
        "rememberDays" => sign_in::remember_days(),
        "attempt" => flow::selector(&session)?,
        "pause" => pause(&session),
    }))
}

/// The front page: the sign-in screen for guests, the feed for everyone else.
pub async fn root(auth: Auth<User>, inertia: Inertia, session: Session) -> laravel::Result<Response> {
    if auth.check().await? {
        return Ok(redirect!(feed::show).into_response());
    }
    inertia.clear_history();

    Ok(sign_in_page(props! {
        "rememberDays" => sign_in::remember_days(),
        "attempt" => flow::selector(&session)?,
        "pause" => pause(&session),
    }))
}

/// Kept by no cache, so that Back and a shared proxy ask again.
fn sign_in_page(props: inertia::Props) -> Response {
    inertia::render("Auth/Login", props)
        .into_response()
        .with_header("cache-control", "private, no-store")
}

/// The choice to be remembered, from what was really sent: a JSON `true`, or `1` or `on` in a
/// plain form. Anything else, or a field sent twice, is refused rather than guessed at.
fn remember_choice(request: &Request) -> laravel::Result<bool> {
    let refused = |field: &str, key: &str| {
        let mut errors = InvalidInput::new();
        errors.add(field, lang::get!(key));
        Err(errors.into())
    };
    let sent = raw_input::fields(request);
    for field in ["email", "password", "remember"] {
        if sent.iter().filter(|(name, _)| name == field).count() > 1 {
            return refused(field, "auth.login_malformed");
        }
    }
    // Seen here, before trimming takes a line break off either end.
    if sent.iter().any(|(name, value)| {
        name == "email" && value.as_deref().is_some_and(|value| value.contains(['\r', '\n', '\0']))
    }) {
        return refused("email", "auth.login_format");
    }
    let body = request.content().map_or(&[][..], |content| content);
    let choice = match serde_json::from_slice::<serde_json::Value>(body) {
        Ok(serde_json::Value::Object(body)) => match body.get("remember") {
            None => Some(false),
            Some(value) => value.as_bool(),
        },
        _ => match sent.iter().find(|(name, _)| name == "remember") {
            None => Some(false),
            Some((_, value)) => matches!(value.as_deref(), Some("1" | "on")).then_some(true),
        },
    };

    match choice {
        Some(choice) => Ok(choice),
        None => refused("remember", "auth.login_malformed"),
    }
}

/// What a form left open in another tab gets: the account in use is not switched.
async fn already_signed_in(request: &Request, user: &User) -> laravel::Result<Response> {
    let next = match sign_in::unfinished(user).await? {
        Some(sign_in::Unfinished::Email) => "/email/verify",
        Some(sign_in::Unfinished::Questionnaire) => "/onboarding",
        None => "/feed",
    };
    if wants_json(request) {
        return Ok(Json(json!({ "code": "signed_in", "next_path": next })).into_response());
    }

    Ok(Redirect::to(next)
        .with("status", lang::get!("auth.login_already", name = user.name))
        .into_response())
}

/// Whether the answer is read by a program rather than shown as a page.
fn wants_json(request: &Request) -> bool {
    request.wants_json() && request.header("x-inertia").is_none()
}

/// One answer for each way a sending can end, as a page or as JSON.
fn answer(request: &Request, outcome: &Outcome) -> Response {
    let (status, code, message) = match outcome {
        Outcome::Refused => (422, "invalid_credentials", lang::get!("auth.login.invalid_credentials")),
        Outcome::Throttled { seconds } => (429, "login_throttled", sign_in::throttled_message(*seconds)),
        Outcome::Unavailable => (
            503,
            "temporary_unavailable",
            lang::get!("auth.login.temporary_unavailable"),
        ),
        Outcome::Busy => (409, "attempt_in_progress", lang::get!("auth.login.still_checking")),
        Outcome::Stale => (409, "form_expired", lang::get!("auth.login.form_expired")),
        Outcome::Challenge if wants_json(request) => {
            return Json(json!({ "code": "challenge_required" })).into_response();
        }
        Outcome::Challenge => return Redirect::to("/two-factor-challenge").status(303).into_response(),
        Outcome::SignedIn { next } if wants_json(request) => {
            return Json(json!({ "code": "signed_in", "next_path": next })).into_response();
        }
        Outcome::SignedIn { next } => return Redirect::to(next.clone()).status(303).into_response(),
    };
    if !wants_json(request) {
        let mut errors = InvalidInput::new();
        errors.add("credentials", message);
        let mut back = Redirect::back().with_errors(&errors).status(303);
        if let Outcome::Throttled { seconds } = outcome {
            let until = laravel::now().timestamp().as_second() + i64::try_from(*seconds).unwrap_or(0);
            back = back.with(PAUSED_UNTIL, until);
        }
        return back.into_response();
    }
    let mut body = json!({ "code": code, "message": message });
    let response = match outcome {
        Outcome::Throttled { seconds } => {
            body["retry_after_seconds"] = json!(seconds);
            Json(body)
                .into_response()
                .with_header("retry-after", seconds.to_string())
        }
        _ => Json(body).into_response(),
    };

    response.with_status(status)
}

/// What a check came to.
enum Checked {
    /// Decided: a second delivery of the sending is told the same.
    Settled(Outcome),
    /// Nothing was decided, so the same sending may be made again.
    Undecided(Outcome),
    /// The answer that carries the cookies of the new session.
    SignedIn(Redirect),
}

async fn sign_in_with(
    auth: &Auth<User>,
    inertia: &Inertia,
    request: &Request,
    form: &Login,
    identifier: LoginIdentifier,
    remember: bool,
    attempt: &str,
) -> laravel::Result<Checked> {
    let user = match sign_in::check(&identifier, &form.password, request.ip(), attempt).await? {
        Ok(user) => user,
        Err(sign_in::Refusal::Credentials) => return Ok(Checked::Settled(Outcome::Refused)),
        // Nothing was looked at, so the same sending may be made again after the wait.
        Err(sign_in::Refusal::Throttled { seconds }) => {
            return Ok(Checked::Undecided(Outcome::Throttled { seconds }));
        }
    };
    // Another request with this session is signing somebody in.
    if !stale_session::claim(request).await {
        return Ok(Checked::Undecided(Outcome::Busy));
    }
    if user.two_factor.is_some() {
        request.session()?.put(
            completion::PENDING,
            Pending {
                attempt: attempt.to_owned(),
                identifier: Some(identifier),
                security_version: user.security_version,
                remember,
            },
        );
        // Nothing is signed in yet: this answers with the challenge. An account has one remember
        // token, which the browsers it is remembered on share; it is left as it is.
        auth.login(&user).with_two_factor().remember(remember).await?;
        // Only an account without a second factor gets past the line above.
        return Err(laravel::abort_with(500, "a second factor was not asked for"));
    }
    let done = match completion::complete(Proof {
        attempt,
        user: &user,
        identifier: Some(&identifier),
        second_factor: false,
        security_version: user.security_version,
        remember,
        new_hash: hashing::upgrade_of(&user, &form.password).await,
        series_mark: Some(limits::mark(&user).await?),
        device: request.cookie(sign_in::DEVICE_COOKIE),
        user_agent: request.header("user-agent"),
        ip: request.ip(),
    })
    .await?
    {
        Ok(done) => done,
        Err(Denied::Replayed) => return Ok(Checked::Settled(Outcome::Stale)),
        Err(denied) => {
            tracing::info!(reason = ?denied, "a sign-in was refused");
            return Ok(Checked::Settled(Outcome::Refused));
        }
    };

    Ok(match landing::enter(auth, inertia, request, done).await {
        Ok(redirect) => Checked::SignedIn(redirect),
        // Stored but not signed in: the next sending makes its own.
        Err(error) => {
            tracing::error!(%error, "a stored sign-in could not be used");
            Checked::Settled(Outcome::Unavailable)
        }
    })
}

pub async fn login(auth: Auth<User>, inertia: Inertia, request: Request) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await? {
        return already_signed_in(&request, &user).await;
    }
    // First, so that every sending counts against where it comes from, a refused one too.
    match sign_in::admit(request.ip()).await {
        Ok(Ok(())) => {}
        Ok(Err(seconds)) => return Ok(answer(&request, &Outcome::Throttled { seconds })),
        Err(error) => {
            tracing::error!(%error, "sign-in limits could not be asked");
            return Ok(answer(&request, &Outcome::Unavailable));
        }
    }
    let remember = remember_choice(&request)?;
    let form: Login = request.validate().await?;
    let Some(identifier) = LoginIdentifier::parse(&form.email) else {
        invalid!(email => lang::get!("auth.login_format"));
    };
    let selector = raw_input::fields(&request)
        .into_iter()
        .find_map(|(name, value)| value.filter(|_| name == "attempt"));
    let sent = format!("{}:{}:{remember}", identifier.kind(), identifier.key());
    let session = request.session()?.clone();
    let ticket = match flow::claim(&session, selector.as_deref(), &sent).await {
        Ok(Claim::Ours(ticket)) => ticket,
        Ok(Claim::Settled(outcome)) => return Ok(answer(&request, &outcome)),
        Err(error) => {
            tracing::error!(%error, "a sign-in could not be started");
            return Ok(answer(&request, &Outcome::Unavailable));
        }
    };

    let attempt = ticket.attempt().to_owned();
    let checked = sign_in_with(&auth, &inertia, &request, &form, identifier, remember, &attempt).await;
    let challenged = matches!(&checked, Err(error) if error.downcast_ref::<TwoFactorRequired>().is_some());
    // Where the session was not replaced, another request may still replace it.
    if !challenged && !matches!(checked, Ok(Checked::SignedIn(_))) {
        stale_session::unclaim(&request).await;
    }

    match checked {
        Ok(Checked::Settled(outcome)) => {
            ticket.finish(&outcome).await;
            Ok(answer(&request, &outcome))
        }
        Ok(Checked::Undecided(outcome)) => {
            ticket.release().await;
            Ok(answer(&request, &outcome))
        }
        Ok(Checked::SignedIn(redirect)) => {
            let response = redirect.status(303).into_response();
            let next = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .unwrap_or("/feed")
                .to_owned();
            ticket.finish(&Outcome::SignedIn { next: next.clone() }).await;
            if !wants_json(&request) {
                return Ok(response);
            }
            // The same cookies, with the answer a program reads.
            let mut body = Json(json!({ "code": "signed_in", "next_path": next })).into_response();
            for cookie in response.headers().get_all("set-cookie") {
                body.headers_mut().append("set-cookie", cookie.clone());
            }
            Ok(body)
        }
        Err(_) if challenged => {
            ticket.finish(&Outcome::Challenge).await;
            Ok(answer(&request, &Outcome::Challenge))
        }
        // Something of ours failed: it is never passed off as a wrong password.
        Err(error) => {
            tracing::error!(%error, "a sign-in could not be decided");
            ticket.release().await;
            Ok(answer(&request, &Outcome::Unavailable))
        }
    }
}

/// Gives up a sign-in that is not finished: a second factor that was asked for, and the forms
/// that were open.
pub async fn cancel(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    if auth.check().await? {
        return Ok(Redirect::to("/feed"));
    }
    session.forget(TWO_FACTOR_CHALLENGE);
    session.forget(completion::PENDING);
    session.forget(landing::REMEMBER_CHOICE);
    session.forget(sessions::UNFINISHED);
    flow::forget(&session);

    Ok(Redirect::to("/login").status(303))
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
    // Before the form is sent: a lost answer must not lose what ties its repeat to it.
    receipt::guest_hash(&session);
    let terms = agreement().await?;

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
            // Absent when nothing is published: there is nothing to agree to.
            "terms" => terms,
            "marketingOffer" => config.marketing.then(|| config.marketing_offer.clone()),
            "passwordPolicy" => passwords::policy(),
        },
    )))
}

/// The terms in force, as the sign-up screen names and links them.
async fn agreement() -> laravel::Result<Option<serde_json::Value>> {
    let Some(version) = legal::current(legal::TERMS).await? else {
        return Ok(None);
    };
    let text = legal::text(legal::TERMS, &version, &lang::locale()).await?;

    Ok(text.map(|text| {
        serde_json::json!({
            "version": text.revision,
            "locale": text.locale,
            "effectiveFrom": text.effective_from,
        })
    }))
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
    let guest = receipt::guest_hash(&session);
    let attempt = form.registration_attempt_id.as_deref().filter(|key| !key.is_empty());
    if let Some(attempt) = attempt
        && let Some(mask) = receipt::replayed(&guest, attempt).await?
    {
        receipt::keep(&session, &mask);
        return Ok(redirect!(check_email));
    }
    // A revision published since the form was opened is read and agreed to anew.
    if legal::current(legal::TERMS).await?.as_ref() != Some(&form.terms_version)
        || legal::text(legal::TERMS, &form.terms_version, &form.terms_locale)
            .await?
            .is_none_or(|text| text.locale != form.terms_locale)
    {
        return Err(registration::stale_terms());
    }
    // Only an outright yes subscribes: true in JSON, or a ticked box in a plain form. An offer
    // that changed meanwhile drops the wish for news and nothing else.
    let asked_for_news = match serde_json::from_slice::<serde_json::Value>(request.content().map_or(&[][..], |b| b)) {
        Ok(body) => body.get("marketing_opt_in") == Some(&serde_json::Value::Bool(true)),
        Err(_) => sent
            .iter()
            .any(|(name, value)| name == "marketing_opt_in" && matches!(value.as_deref(), Some("on" | "1" | "true"))),
    };
    let news_offer =
        (asked_for_news && config.marketing && form.marketing_offer.as_ref() == Some(&config.marketing_offer))
            .then_some(config.marketing_offer.as_str());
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
        terms_version: &form.terms_version,
        terms_locale: &form.terms_locale,
        news_offer,
    };
    // The same for every address, taken or not.
    let key = format!("registration-address:{}", legal::checksum(&normalize_email(&email)));
    if let Err(refused) = rate_limit::attempt(&key, Limit::per_hour(ADDRESS_ATTEMPTS_PER_HOUR)).await? {
        let minutes = (refused.retry_after().as_secs().div_ceil(60)).max(1);
        invalid!(registration => lang::get!("registration.too_often", minutes = minutes));
    }
    // An invitation goes on with the account, whichever browser confirms the address.
    let attached = Attached {
        invitation: invitation_landing::in_session(&session),
        attempt: attempt.map(|attempt| (guest.as_str(), attempt)),
    };
    registration::sign_up(account, attached).await?;

    // Only the masked form, so that the waiting screen still says where to look after a reload.
    receipt::keep(&session, &receipt::receipt_mask(&email));
    Ok(redirect!(check_email))
}

pub async fn check_email(session: Session) -> Response {
    match receipt::shown(&session) {
        Some(mask) => unkept(inertia::render(
            "Auth/CheckEmail",
            props! { "maskedEmail" => mask, "sender" => email_verification::sender() },
        )),
        None => unkept(redirect!(show_register).with("status", lang::get!("registration.receipt_gone"))),
    }
}

pub async fn logout(auth: Auth<User>, inertia: Inertia, request: Request) -> laravel::Result<Redirect> {
    if let Some(user) = auth.user().await? {
        let device = request.cookie(sign_in::DEVICE_COOKIE);
        sessions::forget_remembered(user.id, request.session()?, device.as_deref()).await?;
        sessions::end_current(user.id, request.session()?, Reason::Logout).await?;
        if let Some(device) = device {
            push::detach_device(user.id, &device).await?;
        }
    }
    // Other browsers stay remembered; "log out other devices" and a new password end them.
    stale_session::replacing(&request).await;
    auth.logout_current_device().await?;
    leaving(request.session()?);
    inertia.clear_history();

    Ok(Redirect::to("/").with_header("Clear-Site-Data", "\"cache\""))
}
