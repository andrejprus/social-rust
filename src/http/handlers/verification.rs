use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use serde::Serialize;

use crate::domain::email_verification::{self as verification, Confirmation, VerificationIssue, flow};
use crate::http::handlers::verification_link::page_of;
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
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Screen {
    state: State,
    email: String,
    resend_in: i64,
    failed: bool,
}

#[laravel::auth::page(verification_notice)]
pub async fn notice(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let latest = verification::latest(user.id).await?;
    let state = match &latest {
        _ if user.email_verified_at.is_some() => State::Confirmed,
        Some(issue) if issue.has_expired() => State::Expired,
        _ => State::Waiting,
    };
    let screen = Screen {
        state,
        resend_in: verification::resend_wait(user.id).await?,
        failed: latest.is_some_and(|issue| issue.is_undelivered()),
        email: user.email,
    };

    Ok(inertia::render("Auth/VerifyEmail", props! { "verification" => screen }).into_response())
}

pub async fn resend(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if user.email_verified_at.is_some() {
        return Ok(redirect!(notice));
    }

    let message = if verification::send_link(&user).await? {
        lang::get!("flash.verification_sent")
    } else {
        lang::get!("flash.verification_wait")
    };

    Ok(redirect!(notice).with("status", message))
}

/// The one place the address is confirmed, by its owner pressing for it on the page a letter led
/// to. The flow says which letter; everything else is checked again as it is written.
pub async fn confirm(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Confirm>,
) -> laravel::Result<Redirect> {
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
    }

    Ok(page)
}
