//! Correcting a mistyped address of an account that never confirmed one.

use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::domain::email_verification::{Corrected, correct_address, pending_passed};
use crate::domain::registration::{EmailRule, receipt};
use crate::http::handlers::verification;
use crate::models::User;

/// Marks that the waiting screen follows a correction.
pub const CORRECTED: &str = "email_corrected";

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.email_verified_at.is_some() || pending_passed(&user) {
        return Ok(redirect!(verification::notice).into_response());
    }

    Ok(inertia::render(
        "Auth/ChangeAddress",
        props! {
            "address" => receipt::receipt_mask(&user.email),
            "version" => user.email_version,
        },
    )
    .into_response()
    .with_header("Cache-Control", "no-store, private")
    .with_header("X-Robots-Tag", "noindex"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Correction {
    #[validate(required, EmailRule, label = "attribute.email")]
    email: String,
    /// The version of the address the form showed.
    version: i64,
    #[validate(required, max_length(32))]
    attempt: String,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Correction>,
) -> laravel::Result<Redirect> {
    let corrected = correct_address(user.id, &form.email, form.version, &form.attempt).await?;
    let notice = redirect!(verification::notice);
    Ok(match corrected {
        Corrected::Changed(intent) => {
            intent.dispatch().await?;
            session.put(CORRECTED, true);
            notice.with("status", lang::get!("flash.address_corrected"))
        }
        Corrected::Repeated => notice.with("status", lang::get!("flash.address_corrected")),
        Corrected::Verified => notice,
        Corrected::Same => invalid!(email => lang::get!("verify.same_address")),
        Corrected::Wait => invalid!(email => lang::get!("verify.address_wait")),
        Corrected::Taken => invalid!(email => lang::get!("verify.address_unavailable")),
        Corrected::Stale => redirect!(edit).with("status", lang::get!("flash.verification_changed")),
        Corrected::Closed => notice.with("status", lang::get!("flash.verification_closed")),
    })
}
