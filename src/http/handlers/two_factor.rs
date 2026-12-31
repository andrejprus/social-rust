use laravel::auth::{Auth, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::domain::login as sign_in;
use crate::domain::login::admission;
use crate::domain::login::completion::{self, Completed, Denied, Pending, Proof};
use crate::domain::login::limits;
use crate::domain::notifications::push;
use crate::domain::passwords::hashing;
use crate::domain::security::{self, SecurityEvent};
use crate::domain::sessions::{self, Reason};
use crate::http::handlers::auth;
use crate::http::handlers::landing;
use crate::http::handlers::password_renewal;
use crate::http::middleware::stale_session;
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

pub async fn challenge(
    auth: Auth<User>,
    two_factor: TwoFactor<User>,
    inertia: Inertia,
    request: Request,
) -> laravel::Result<Redirect> {
    let form: Challenge = request.validate().await?;
    let Some(user) = two_factor.challenged_user().await? else {
        return Ok(redirect!(auth::show_login));
    };
    let session = request.session()?;
    // A challenge begun before this was kept has only the choice to be remembered.
    let pending = session.get::<Pending>(completion::PENDING).unwrap_or_else(|| Pending {
        attempt: laravel::str::random(43),
        identifier: None,
        security_version: user.security_version,
        remember: session.get::<bool>(landing::REMEMBER_CHOICE).unwrap_or(false),
    });
    // A ban may have started after the password was checked. Refused like a wrong pair.
    if admission::admit(&user).is_err() || user.security_version != pending.security_version {
        tracing::info!(reason = "frozen", "a sign-in was refused");
        invalid!(code => lang::get!("auth.login.invalid_credentials"));
    }
    if !stale_session::claim(&request).await {
        invalid!(code => lang::get!("auth.login.still_checking"));
    }
    let done = match second_step(&two_factor, &request, &user, &form.code, &pending).await {
        Ok(Ok(done)) => done,
        Ok(Err(denied)) => {
            stale_session::unclaim(&request).await;
            tracing::info!(reason = ?denied, "a sign-in was refused");
            invalid!(code => lang::get!("auth.login.invalid_credentials"));
        }
        Err(error) => {
            stale_session::unclaim(&request).await;
            return Err(error);
        }
    };
    // The password is no longer at hand, so an outdated hash asks for it once more.
    if hashing::needs_upgrade(&done.user.password) {
        session.put(password_renewal::OFFERED, true);
    }

    landing::enter(&auth, &inertia, &request, done).await
}

/// Spends the code and stores the sign-in. A code that was right stays spent whatever follows.
async fn second_step(
    two_factor: &TwoFactor<User>,
    request: &Request,
    user: &User,
    code: &Password,
    pending: &Pending,
) -> laravel::Result<Result<Completed, Denied>> {
    let user = two_factor.verify(user, code).await?;

    completion::complete(Proof {
        attempt: &pending.attempt,
        user: &user,
        identifier: pending.identifier.as_ref(),
        second_factor: true,
        security_version: pending.security_version,
        remember: pending.remember,
        new_hash: None,
        // The failures of the password before it are forgiven only now that the code was right.
        series_mark: Some(limits::mark(&user).await?),
        device: request.cookie(sign_in::DEVICE_COOKIE),
        user_agent: request.header("user-agent"),
        ip: request.ip(),
    })
    .await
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

/// A second factor is set up only by someone who has shown that the address is theirs: whoever
/// signed up with another person's address must not be able to lock its owner out.
fn require_confirmed_email(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.email_verified_at.is_some(), 403)
}

pub async fn enable(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
) -> laravel::Result<Redirect> {
    require_confirmed_email(&user)?;
    two_factor.enable().await?;

    Ok(Redirect::back())
}

/// Turning two-factor on or off ends the account's other sessions; this records it.
async fn end_others(user: &User, request: &Request) -> laravel::Result<()> {
    let current = sessions::current_id(request.session()?);
    sessions::end_others(user.id, current.as_deref(), Reason::TwoFactorChanged).await?;
    push::detach_others(user.id, request.cookie(sign_in::DEVICE_COOKIE).as_deref()).await
}

pub async fn confirm(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    require_confirmed_email(&user)?;
    let form: ConfirmTwoFactor = request.validate().await?;
    two_factor.confirm(&form.code).await?;
    end_others(&user, &request).await?;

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

pub async fn disable(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    two_factor.disable().await?;
    // Only enabled two-factor was part of what keeps sessions signed in.
    if user.two_factor.is_some() {
        end_others(&user, &request).await?;
    }

    Ok(Redirect::back().with("status", lang::get!("flash.two_factor_disabled")))
}
