//! What opening a confirmation letter leads to: the signed link, the clean page it hands over
//! to, and the ways on from there. None of it changes the account.

use laravel::auth::Auth;
use laravel::http::Request;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::url::InvalidSignature;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::email_verification::{self as verification, Standing, VerificationIssue, flow};
use crate::domain::login as sign_in;
use crate::domain::notifications::push;
use crate::domain::registration::receipt;
use crate::domain::sessions::{self, Reason};
use crate::http::handlers::landing;
use crate::http::handlers::verification::{Contact, contact, next_after_confirmation};
use crate::http::middleware::leaving;
use crate::models::User;

/// Marks that the sign-in page was opened to confirm through this flow.
pub const SIGNING_IN: &str = "email_sign_in";

/// The clean address of a flow's page: it names nothing about the link or the account.
pub fn page_of(flow: &str) -> String {
    format!("/email/verify/preview?flow={flow}")
}

/// Kept by no cache and listed by no search engine.
fn private(response: impl IntoResponse, referrer: &'static str) -> Response {
    response
        .into_response()
        .with_header("Cache-Control", "no-store, private")
        .with_header("Referrer-Policy", referrer)
        .with_header("X-Robots-Tag", "noindex")
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    LoginRequired,
    AccountMismatch,
    ReadyToConfirm,
    VerifiedNow,
    AlreadyVerified,
    InvalidLink,
    ExpiredLink,
    ContextExpired,
    RevokedLink,
    VerificationUnavailable,
    RegistrationExpired,
    NoLongerValid,
}

impl State {
    /// What a signed link can come to before a flow is made for it.
    fn of_entry(result: &str) -> Option<Self> {
        match result {
            "invalid_link" => Some(Self::InvalidLink),
            "revoked_link" => Some(Self::RevokedLink),
            "no_longer_valid" => Some(Self::NoLongerValid),
            "verification_unavailable" => Some(Self::VerificationUnavailable),
            _ => None,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Screen {
    state: State,
    signed_in: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    flow: Option<String>,
    /// The mask of the owner's address; shown to the owner only.
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
    /// The owner's unconfirmed address and what may be done about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    contact: Option<Contact>,
    /// Who is signed in on a mismatch, so that a switch asked for by a stale page ends nobody
    /// else's session.
    #[serde(skip_serializing_if = "Option::is_none")]
    actor: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verified_at: Option<String>,
    /// Where the way on leads once the address is confirmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<&'static str>,
}

impl Screen {
    fn new(state: State, user: Option<&User>) -> Self {
        Self {
            state,
            signed_in: user.is_some(),
            flow: None,
            email: None,
            actor: None,
            contact: None,
            verified_at: None,
            next: None,
        }
    }

    /// What only the owner of the letter is told.
    async fn of_owner(mut self, user: &User) -> laravel::Result<Self> {
        self.email = Some(receipt::receipt_mask(&user.email));
        match user.email_verified_at {
            Some(at) => {
                self.verified_at = Some(at.to_string());
                self.next = Some(next_after_confirmation(user).await?);
            }
            None => self.contact = Some(contact(user).await?),
        }

        Ok(self)
    }
}

/// The signed link of a letter. The signature is checked before anything about an account is
/// read, and the link is exchanged for an address that carries nothing of it.
#[laravel::auth::page(verify_email)]
pub async fn entry(Params((id, hash)): Params<(String, String)>, request: Request) -> laravel::Result<Response> {
    // The signed address is named to nothing.
    let hand_over = |to: String| private(Redirect::to(to), "no-referrer");
    let result = |result: &str| Ok(hand_over(format!("/email/verify/preview?result={result}")));
    // An expired signature is still a true one; the page tells the two apart.
    if matches!(request.validate_signature(&[]), Err(InvalidSignature::Incorrect)) {
        return result("invalid_link");
    }
    let found = match VerificationIssue::first_where(VerificationIssue::public_id.eq(id.clone())).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, "a confirmation link could not be looked up");
            return result("verification_unavailable");
        }
    };
    let Some(issue) = found.filter(|issue| issue.link_hash() == hash) else {
        // A true signature and no record: the link was made before (it named the account by its
        // number), or its registration has been removed.
        return result(if id.parse::<u64>().is_ok() {
            "revoked_link"
        } else {
            "no_longer_valid"
        });
    };
    let flow = flow::open(request.session()?, issue.id);

    Ok(hand_over(page_of(&flow)))
}

#[laravel::query]
pub struct PageQuery {
    flow: Option<String>,
    result: Option<String>,
}

async fn screen(user: Option<&User>, query: &PageQuery, session: &Session) -> laravel::Result<Screen> {
    if let Some(state) = query.result.as_deref().and_then(State::of_entry) {
        return Ok(Screen::new(state, user));
    }
    let Some(flow) = query.flow.as_deref().and_then(|id| flow::find(session, id)) else {
        return Ok(Screen::new(State::ContextExpired, user));
    };
    let Some(issue) = VerificationIssue::find(flow.issue).await? else {
        return Ok(Screen::new(State::RevokedLink, user));
    };
    let owner = user.filter(|user| user.id == issue.user_id);
    let state = match (user, owner) {
        (_, Some(owner)) => match verification::standing(&issue, owner)? {
            Standing::Verified if flow.done => State::VerifiedNow,
            Standing::Verified => State::AlreadyVerified,
            Standing::Revoked => State::RevokedLink,
            Standing::Expired => State::ExpiredLink,
            Standing::Unavailable => State::VerificationUnavailable,
            Standing::RegistrationExpired => State::RegistrationExpired,
            Standing::Open if flow.has_lapsed() => State::ContextExpired,
            Standing::Open => State::ReadyToConfirm,
        },
        // Nobody else is told more about the letter than that its link ran out.
        _ if issue.has_expired() => State::ExpiredLink,
        _ if flow.has_lapsed() => State::ContextExpired,
        (Some(_), None) => State::AccountMismatch,
        (None, None) => State::LoginRequired,
    };
    let mut screen = Screen::new(state, user);
    screen.flow = Some(flow.id);
    screen.actor = user.filter(|_| state == State::AccountMismatch).map(|user| user.id);

    match owner {
        Some(owner) => screen.of_owner(owner).await,
        None => Ok(screen),
    }
}

pub async fn preview(auth: Auth<User>, Query(query): Query<PageQuery>, request: Request) -> laravel::Result<Response> {
    let user = auth.user().await?;
    let screen = match screen(user.as_ref(), &query, request.session()?).await {
        Ok(screen) => screen,
        Err(error) => {
            tracing::warn!(%error, "a confirmation page could not be worked out");
            // The flow is kept, so that trying again has something to try with.
            let mut screen = Screen::new(State::VerificationUnavailable, user.as_ref());
            screen.flow = query.flow;
            screen
        }
    };

    // This address holds nothing secret, and the document it loads goes on to other screens: with
    // no referrer, a refused form there would be sent back here instead of to where it was sent from.
    Ok(private(
        inertia::render("Auth/VerifyLink", props! { "link" => screen }),
        "same-origin",
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct Selector {
    #[validate(required, max_length(32))]
    flow: String,
}

/// Leads a guest to the ordinary sign-in, which brings them back to the flow's page.
pub async fn sign_in_first(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<Selector>,
) -> laravel::Result<Redirect> {
    let page = page_of(&form.flow);
    let Some(chosen) = flow::find(&session, &form.flow) else {
        return Ok(Redirect::to(page));
    };
    // The page of an expired letter offers to log in however long it has been open: signing in
    // confirms nothing.
    let lapsed = chosen.has_lapsed()
        && VerificationIssue::find(chosen.issue)
            .await?
            .is_none_or(|issue| !issue.has_expired());
    if auth.check().await? || lapsed {
        return Ok(Redirect::to(page));
    }
    session.put(landing::INTENDED, page);
    session.put(SIGNING_IN, form.flow);

    Ok(redirect!(crate::http::handlers::auth::show_login))
}

/// Gives a flow up: the link in the letter stays as it was.
pub async fn cancel(auth: Auth<User>, session: Session, Valid(form): Valid<Selector>) -> laravel::Result<Redirect> {
    flow::close(&session, &form.flow);
    session.forget(SIGNING_IN);
    if session.get::<String>(landing::INTENDED) == Some(page_of(&form.flow)) {
        session.forget(landing::INTENDED);
    }

    Ok(Redirect::to(match auth.user().await? {
        Some(user) if user.email_verified_at.is_none() => "/email/verify",
        Some(_) => "/feed",
        None => "/login",
    }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Switch {
    #[validate(required, max_length(32))]
    flow: String,
    actor: u64,
}

/// Signs this browser out to sign in as the account the letter was sent for. Only this browser:
/// other devices stay as they are.
pub async fn switch(auth: Auth<User>, session: Session, valid: ValidRequest<Switch>) -> laravel::Result<Response> {
    let (form, request) = valid.into_parts();
    let page = page_of(&form.flow);
    let user = auth.user().await?.filter(|user| user.id == form.actor);
    let (Some(user), Some(chosen)) = (user, flow::find(&session, &form.flow)) else {
        return Ok(Redirect::to(page).into_response());
    };
    let issue = VerificationIssue::find(chosen.issue).await?;
    if issue.is_none_or(|issue| issue.user_id == user.id) {
        return Ok(Redirect::to(page).into_response());
    }
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    sessions::forget_remembered(user.id, &session, device.as_deref()).await?;
    sessions::end_current(user.id, &session, Reason::Logout).await?;
    if let Some(device) = device {
        push::detach_device(user.id, &device).await?;
    }
    auth.logout_current_device().await?;
    // Signing out left an empty session: only the chosen flow goes into it.
    leaving(&session);
    inertia::clear_history()?;
    session.put(landing::INTENDED, &page);
    session.put(SIGNING_IN, &chosen.id);
    flow::carry(&session, chosen);

    Ok(Redirect::to("/login")
        .with_header("Clear-Site-Data", "\"cache\"")
        .into_response())
}
