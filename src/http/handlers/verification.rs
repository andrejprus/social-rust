use laravel::http::Request;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::url::InvalidSignature;
use serde::Serialize;

use crate::domain::email_verification::{self as verification, Confirmation, Standing, VerificationIssue};
use crate::models::User;

/// The one-time permission to confirm, left in the session by opening a link.
const CONTEXT: &str = "email_verification";

#[laravel::input]
#[validate(authenticated)]
pub struct Confirm {
    #[validate(required, max_length(64), label = "attribute.code")]
    token: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Waiting,
    Expired,
    Confirmed,
    Preview,
    Invalid,
    Mismatch,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Screen {
    state: State,
    email: String,
    resend_in: i64,
    failed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<String>,
}

async fn screen(user: &User, state: State) -> laravel::Result<Screen> {
    Ok(Screen {
        state,
        email: user.email.clone(),
        resend_in: verification::resend_wait(user.id).await?,
        failed: verification::latest(user.id)
            .await?
            .is_some_and(|issue| issue.is_undelivered()),
        token: None,
        link: None,
    })
}

fn render(screen: Screen) -> Response {
    inertia::render("Auth/VerifyEmail", props! { "verification" => screen }).into_response()
}

async fn show(user: &User, state: State) -> laravel::Result<Response> {
    Ok(render(screen(user, state).await?))
}

#[laravel::auth::page(verification_notice)]
pub async fn notice(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let state = match verification::latest(user.id).await? {
        _ if user.email_verified_at.is_some() => State::Confirmed,
        Some(issue) if issue.has_expired() => State::Expired,
        _ => State::Waiting,
    };

    show(&user, state).await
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

/// Shows what a link would do. Opening it changes nothing about the account.
#[laravel::auth::page(verify_email)]
pub async fn preview(
    Authenticated(user): Authenticated<User>,
    Params((id, hash)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let signature = request.validate_signature(&[]);
    if matches!(signature, Err(error) if error != InvalidSignature::Expired) {
        return show(&user, State::Invalid).await;
    }
    let found = VerificationIssue::first_where(VerificationIssue::public_id.eq(id)).await?;
    let Some(issue) = found.filter(|issue| issue.link_hash() == hash) else {
        return show(&user, State::Invalid).await;
    };
    if issue.user_id != user.id {
        // Nothing about the link's owner is shown; the link is only offered for another sign-in.
        let link = match request.uri().query() {
            Some(query) => format!("{}?{query}", request.path()),
            None => request.path().to_owned(),
        };

        return Ok(render(Screen {
            link: Some(link),
            ..screen(&user, State::Mismatch).await?
        }));
    }
    let state = match verification::standing(&issue, &user)? {
        Standing::Verified => State::Confirmed,
        Standing::Expired => State::Expired,
        Standing::Open if signature.is_err() => State::Expired,
        Standing::Open => State::Preview,
        Standing::Revoked | Standing::Unavailable | Standing::RegistrationExpired => State::Invalid,
    };
    if !matches!(state, State::Preview) {
        return show(&user, state).await;
    }

    let token = laravel::str::random(40);
    request.session()?.put(CONTEXT, (issue.id, token.clone()));

    Ok(render(Screen {
        token: Some(token),
        ..screen(&user, state).await?
    }))
}

pub async fn confirm(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Confirm>,
) -> laravel::Result<Redirect> {
    let issue = match session.pull::<(u64, String)>(CONTEXT) {
        Some((issue, token)) if token == form.token => VerificationIssue::find(issue).await?,
        _ => None,
    };
    let outcome = match issue.filter(|issue| issue.user_id == user.id) {
        Some(issue) => verification::confirm(&user, &issue).await?,
        // A repeated submission finds the context used up.
        None if user.email_verified_at.is_some() => Confirmation::Confirmed,
        None => Confirmation::Superseded,
    };

    Ok(match outcome {
        Confirmation::Confirmed => Redirect::intended(notice, ()).with("status", lang::get!("flash.email_verified")),
        Confirmation::Expired | Confirmation::Superseded => {
            redirect!(notice).with("status", lang::get!("flash.verification_invalid"))
        }
    })
}
