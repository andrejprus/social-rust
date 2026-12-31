use laravel::http::StatusCode;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::domain::email_verification::{
    self as verification, Availability, Command, Confirmation, Requested, VerificationIssue, flow,
};
use crate::domain::keyed;
use crate::domain::profiles;
use crate::domain::registration::receipt;
use crate::domain::sessions;
use crate::http::handlers::verification_address;
use crate::http::handlers::verification_link::page_of;
use crate::http::middleware::stale_session;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
pub struct Confirm {
    #[validate(required, max_length(32))]
    flow: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Waiting,
    Expired,
    Confirmed,
    /// The time to confirm the registration has passed.
    Closed,
}

/// The address waiting to be confirmed, as its owner's screens show it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    /// The mask of the address.
    pub email: String,
    /// Sent back with a request made from the screen, so that a screen that is behind asks for
    /// nothing.
    version: i64,
    /// Unix milliseconds, both: the screen counts from their difference, not by its own clock.
    server_now: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    available_at: Option<i64>,
    resend: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    delivery: Option<&'static str>,
    /// By when the registration has to be confirmed; a letter's own lifetime is another matter.
    #[serde(skip_serializing_if = "Option::is_none")]
    deadline: Option<String>,
}

pub async fn contact(user: &User) -> laravel::Result<Contact> {
    let (resend, available_at) = match verification::availability(user).await? {
        Availability::Now => ("now", None),
        Availability::Later(at) => ("later", Some(at.as_millisecond())),
        Availability::Never => ("never", None),
        Availability::Blocked => ("blocked", None),
    };

    Ok(Contact {
        email: receipt::receipt_mask(&user.email),
        version: user.email_version,
        server_now: laravel::now().timestamp().as_millisecond(),
        available_at,
        resend,
        delivery: verification::delivery_of(user).await?,
        deadline: user.pending_until.map(|at| at.to_string()),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Screen {
    state: State,
    /// Which account this is about, without naming it: a screen that is handed another account's
    /// state loads anew instead of mixing the two.
    account: String,
    #[serde(flatten)]
    contact: Contact,
    #[serde(skip_serializing_if = "Option::is_none")]
    verified_at: Option<String>,
    /// Where the way on leads once the address is confirmed.
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<&'static str>,
}

/// Where a confirmed account goes on: the questionnaire it has not finished, or the portal.
pub async fn next_after_confirmation(user: &User) -> laravel::Result<&'static str> {
    Ok(if profiles::find(user.id).await?.is_none() {
        "/onboarding"
    } else {
        "/feed"
    })
}

#[laravel::auth::page(verification_notice)]
pub async fn notice(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let verified = user.email_verified_at.is_some();
    let latest = verification::latest(user.id).await?;
    let state = match &latest {
        _ if verified => State::Confirmed,
        _ if verification::pending_passed(&user) => State::Closed,
        Some(issue) if issue.has_expired() => State::Expired,
        _ => State::Waiting,
    };
    let screen = Screen {
        state,
        account: keyed::hex(&format!("verification-screen:{}", user.id))?,
        contact: contact(&user).await?,
        verified_at: user.email_verified_at.map(|at| at.to_string()),
        next: match verified {
            true => Some(next_after_confirmation(&user).await?),
            false => None,
        },
    };
    // Read once, after a correction, to lead the eye to the new address.
    let corrected = session.pull::<bool>(verification_address::CORRECTED).unwrap_or(false);

    Ok(inertia::render(
        "Auth/VerifyEmail",
        props! {
            "verification" => screen,
            "corrected" => corrected,
            "sender" => verification::sender(),
        },
    )
    .into_response()
    .with_header("Cache-Control", "no-store, private")
    .with_header("X-Robots-Tag", "noindex"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Resend {
    /// Names one press, so that sending it again asks for no second letter.
    #[validate(required, max_length(32))]
    attempt: String,
    version: i64,
}

pub async fn resend(
    Authenticated(user): Authenticated<User>,
    valid: ValidRequest<Resend>,
) -> laravel::Result<Response> {
    if user.email_verified_at.is_some() {
        return Ok(redirect!(notice).into_response());
    }
    let (form, request) = valid.into_parts();
    let command = Command::Resend {
        attempt: form.attempt,
        version: form.version,
    };
    let message = match verification::request(user.id, command).await? {
        Requested::Queued(intent) => {
            intent.dispatch().await?;
            lang::get!("flash.verification_sent")
        }
        Requested::Repeated => lang::get!("flash.verification_sent"),
        Requested::Wait(until) => {
            if request.header("x-inertia").is_none() && request.expects_json() {
                let seconds = (until.as_second() - laravel::now().timestamp().as_second()).max(1);

                return Ok(StatusCode::TOO_MANY_REQUESTS
                    .into_response()
                    .with_header("Retry-After", seconds.to_string()));
            }
            lang::get!("flash.verification_wait")
        }
        Requested::Verified => return Ok(redirect!(notice).into_response()),
        Requested::Closed => lang::get!("flash.verification_closed"),
        Requested::Changed => lang::get!("flash.verification_changed"),
    };

    Ok(Redirect::back().with("status", message).into_response())
}

/// The one place the address is confirmed, by its owner pressing for it on the page a letter led
/// to. The flow says which letter; everything else is checked again as it is written.
pub async fn confirm(
    Authenticated(user): Authenticated<User>,
    session: Session,
    valid: ValidRequest<Confirm>,
) -> laravel::Result<Redirect> {
    let (form, request) = valid.into_parts();
    let page = Redirect::to(page_of(&form.flow));
    // Without the flow there is no right to confirm; the page says to open the letter again.
    let Some(held) = flow::find(&session, &form.flow) else {
        return Ok(page);
    };
    let issue = VerificationIssue::find(held.issue)
        .await?
        .filter(|issue| issue.user_id == user.id);
    let Some(issue) = issue else {
        return Ok(page);
    };
    // A lapsed page confirms nothing; what was confirmed through it is still shown.
    if held.has_lapsed() && user.email_verified_at.is_none() {
        return Ok(page);
    }
    // The flow is kept on failure, so that the same button works once the cause has passed.
    if verification::confirm(&user, &issue).await? == Confirmation::Confirmed {
        flow::finish(&session, held);
        // The session now reaches more, so it takes a new id.
        sessions::promote(user.id, &session).await?;
        stale_session::replacing(&request).await;
        session.regenerate()?;
    }

    Ok(page)
}
