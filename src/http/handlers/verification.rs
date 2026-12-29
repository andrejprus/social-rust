use laravel::auth::{EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::pages;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn notice(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(pages::home, ()).into_response();
    }

    inertia::render("Auth/VerifyEmail", props! {}).into_response()
}

pub async fn resend(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(pages::home, ()));
    }

    verification.send_link(&user).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.verification_sent")))
}

#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if let Err(error) = verification.verify().await {
        if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() {
            return Ok(redirect!(notice).with("status", lang::get!("flash.verification_invalid")));
        }

        return Err(error);
    }

    Ok(Redirect::intended(pages::home, ()).with("status", lang::get!("flash.email_verified")))
}
