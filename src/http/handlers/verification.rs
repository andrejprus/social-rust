use laravel::http::Request;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::url::InvalidSignature;
use serde_json::{Value, json};

use crate::domain::email_verification::{self as verification, Confirmation};
use crate::models::User;

/// The one-time permission to confirm, left in the session by opening a link.
const CONTEXT: &str = "email_verification";

#[laravel::input]
#[validate(authenticated)]
pub struct Confirm {
    #[validate(required, max_length(64), label = "attribute.code")]
    token: String,
}

async fn screen(user: &User, state: &str, extra: Value) -> laravel::Result<Response> {
    let record = verification::find(user).await?;
    let mut props = json!({
        "state": state,
        "email": user.email,
        "resendIn": verification::resend_wait(record.as_ref()),
        "failed": record.is_some_and(|record| record.failed_at.is_some()),
    });
    if let (Some(props), Value::Object(extra)) = (props.as_object_mut(), extra) {
        props.extend(extra);
    }

    Ok(inertia::render("Auth/VerifyEmail", props! { "verification" => props }).into_response())
}

#[laravel::auth::page(verification_notice)]
pub async fn notice(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    let state = match verification::find(&user).await? {
        _ if user.email_verified_at.is_some() => "confirmed",
        Some(record) if verification::has_expired(&record) => "expired",
        _ => "waiting",
    };

    screen(&user, state, json!({})).await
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
    Params((id, nonce)): Params<(String, String)>,
    request: Request,
) -> laravel::Result<Response> {
    let signature = request.validate_signature(&[]);
    if matches!(signature, Err(error) if error != InvalidSignature::Expired) {
        return screen(&user, "invalid", json!({})).await;
    }
    if id != user.id.to_string() {
        // Nothing about the link's owner is shown; the link is only offered for another sign-in.
        let link = match request.uri().query() {
            Some(query) => format!("{}?{query}", request.path()),
            None => request.path().to_owned(),
        };

        return screen(&user, "mismatch", json!({ "link": link })).await;
    }
    let record = verification::find(&user).await?;
    let current = record.is_some_and(|record| verification::is_current(&record, &user, &nonce));
    if !current {
        return screen(&user, "invalid", json!({})).await;
    }
    if user.email_verified_at.is_some() {
        return screen(&user, "confirmed", json!({})).await;
    }
    if signature.is_err() {
        return screen(&user, "expired", json!({})).await;
    }

    let token = laravel::str::random(40);
    request.session()?.put(CONTEXT, (user.id, nonce, token.clone()));

    screen(&user, "preview", json!({ "token": token })).await
}

pub async fn confirm(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Confirm>,
) -> laravel::Result<Redirect> {
    let context = session.pull::<(u64, String, String)>(CONTEXT);
    let outcome = match context {
        Some((owner, nonce, token)) if owner == user.id && token == form.token => {
            verification::confirm(&user, &nonce).await?
        }
        // A repeated submission finds the context used up.
        _ if user.email_verified_at.is_some() => Confirmation::Confirmed,
        _ => Confirmation::Superseded,
    };

    Ok(match outcome {
        Confirmation::Confirmed => Redirect::intended(notice, ()).with("status", lang::get!("flash.email_verified")),
        Confirmation::Expired | Confirmation::Superseded => {
            redirect!(notice).with("status", lang::get!("flash.verification_invalid"))
        }
    })
}
