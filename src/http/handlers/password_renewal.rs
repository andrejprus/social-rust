//! Writing an outdated password hash again where the password was not at hand at the moment it
//! was due: after a second factor, and whenever the password is confirmed. Also what keeps a
//! browser signed in, and confirmed, across a new hash.

use std::time::{Duration, SystemTime};

use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::domain::login as sign_in;
use crate::domain::passwords::hashing::{self, Keep};
use crate::domain::passwords::{ExistingPassword, Secret};
use crate::domain::sessions;
use crate::http::handlers::feed;
use crate::http::middleware::stale_session;
use crate::models::User;

/// Set by the sign-in that could not renew the hash itself.
pub const OFFERED: &str = "password.renewal";
/// Where the framework notes a confirmed password, which signing in again would forget.
const CONFIRMED_AT: &str = "auth.password_confirmed_at";
/// Where the framework keeps a second factor that is being set up, which it would forget too.
const TWO_FACTOR_SETUP: &str = "auth.two_factor_setup";

#[laravel::input]
#[validate(authenticated)]
pub struct Renewal {
    #[validate(ExistingPassword, label = "attribute.password")]
    password: Secret,
}

pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> Response {
    if !session.has(OFFERED) || !hashing::needs_upgrade(&user.password) {
        session.forget(OFFERED);
        return Redirect::intended(feed::show, ()).into_response();
    }

    inertia::render("Auth/ConfirmPassword", props! { "renewal" => true }).into_response()
}

pub async fn store(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let form: Renewal = request.validate().await?;
    if request.session()?.has(OFFERED) {
        if let Some(refused) = hashing::verify_present(&user, &form.password).await? {
            invalid!(password => refused.message());
        }
        while_signed_in(&auth, &request, &form.password).await?;
        request.session()?.forget(OFFERED);
    }

    Ok(Redirect::intended(feed::show, ()))
}

/// Not now: the old form keeps working and the offer comes again with the next sign-in.
pub async fn destroy(session: Session) -> Redirect {
    session.forget(OFFERED);

    Redirect::intended(feed::show, ())
}

/// Renews the signed-in account's hash if it is due, and keeps this browser signed in across it.
/// Only for a password that has just been verified.
pub async fn while_signed_in(auth: &Auth<User>, request: &Request, password: &Secret) -> laravel::Result<()> {
    let Some(user) = auth.user().await?.filter(|user| hashing::needs_upgrade(&user.password)) else {
        return Ok(());
    };
    let session = sessions::current_id(request.session()?);
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    let keep = Keep {
        session: session.as_deref(),
        device: device.as_deref(),
    };
    // A password changed elsewhere meanwhile ends this session by itself.
    if let Some(user) = hashing::renew(user, password, keep).await? {
        sign_in_again(auth, request, &user).await?;
    }

    Ok(())
}

/// Keeps this browser signed in after the account's hash changed: the session holds a mark of the
/// old one and would be refused from the next request on.
pub async fn sign_in_again(auth: &Auth<User>, request: &Request, user: &User) -> laravel::Result<()> {
    let session = request.session()?;
    let remembered = match sessions::current_id(session) {
        Some(id) => sessions::find(user.id, &id).await?.is_some_and(|row| row.remembered),
        None => false,
    };
    let kept = [CONFIRMED_AT, TWO_FACTOR_SETUP].map(|key| (key, session.get::<serde_json::Value>(key)));
    stale_session::replacing(request).await;
    auth.login(user).remember(remembered).await?;
    for (key, value) in kept {
        if let Some(value) = value {
            session.put(key, value);
        }
    }

    Ok(())
}

/// Notes that the password was confirmed now, which the routes that ask for it read.
pub fn note_confirmed(session: &Session) {
    // The application's clock, which the routes compare it with.
    let seconds = laravel::now().timestamp().as_second().unsigned_abs();
    session.put(CONFIRMED_AT, SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
}
