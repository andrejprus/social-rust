use laravel::auth::TwoFactor;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::domain::login as sign_in;
use crate::domain::security::{self, SecurityEvent};
use crate::http::handlers::auth;
use crate::http::handlers::landing;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(required, label = "attribute.code")]
    code: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmTwoFactor {
    #[validate(required, label = "attribute.code")]
    code: Password,
}

#[laravel::auth::page(two_factor_challenge)]
pub async fn show_challenge(two_factor: TwoFactor<User>) -> laravel::Result<Response> {
    if two_factor.challenged_user().await?.is_none() {
        return Ok(redirect!(auth::show_login).into_response());
    }

    Ok(inertia::render("Auth/TwoFactorChallenge", props! {}).into_response())
}

pub async fn challenge(two_factor: TwoFactor<User>, inertia: Inertia, request: Request) -> laravel::Result<Redirect> {
    let form: Challenge = request.validate().await?;
    // A freeze may have started after the password was checked.
    if let Some(until) = two_factor
        .challenged_user()
        .await?
        .and_then(|user| user.frozen_until.filter(|_| user.is_frozen()))
    {
        invalid!(code => sign_in::frozen_message(until));
    }
    let user = two_factor.challenge(&form.code).await?;
    inertia.clear_history();

    landing::complete(&user, &request).await
}

pub async fn show(user: Authenticated<User>, two_factor: TwoFactor<User>) -> laravel::Result<Page> {
    let setup = match two_factor.pending()? {
        Some(setup) => Some(json!({
            "qrCode": setup.qr_code_svg()?,
            "key": setup.secret(),
        })),
        None => None,
    };

    let credentials = user.two_factor.clone();

    Ok(inertia::render(
        "Settings/TwoFactor",
        props! {
            setup => setup,
            // Only when the page asks for them by name, so no ordinary visit carries them.
            "recoveryCodes" => inertia::optional(async move || {
                credentials.map(|credentials| credentials.recovery_codes().to_vec())
            }),
        },
    ))
}

pub async fn enable(two_factor: TwoFactor<User>) -> laravel::Result<Redirect> {
    two_factor.enable().await?;

    Ok(Redirect::back())
}

pub async fn confirm(two_factor: TwoFactor<User>, form: Valid<ConfirmTwoFactor>) -> laravel::Result<Redirect> {
    two_factor.confirm(&form.code).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.two_factor_enabled")))
}

pub async fn regenerate_recovery_codes(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
) -> laravel::Result<Redirect> {
    two_factor.regenerate_recovery_codes().await?;
    // The framework's event also fires while two-factor is being turned on, which has its own
    // mail, so this one is sent from here.
    if user.two_factor.is_some() {
        security::tell(&user, SecurityEvent::RecoveryCodesRegenerated).await?;
    }

    Ok(Redirect::back().with("status", lang::get!("flash.recovery_codes_regenerated")))
}

pub async fn disable(two_factor: TwoFactor<User>) -> laravel::Result<Redirect> {
    two_factor.disable().await?;

    Ok(Redirect::back().with("status", lang::get!("flash.two_factor_disabled")))
}
