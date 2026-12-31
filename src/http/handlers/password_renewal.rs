//! Writing an outdated password hash again where the password was not at hand at the moment it
//! was due: after a second factor, and whenever the password is confirmed.

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::domain::login as sign_in;
use crate::domain::passwords::hashing::{self, Keep};
use crate::domain::sessions;
use crate::http::handlers::feed;
use crate::models::User;

/// Set by the sign-in that could not renew the hash itself.
pub const OFFERED: &str = "password.renewal";
/// Where the framework notes a confirmed password, which signing in again would forget.
const CONFIRMED_AT: &str = "auth.password_confirmed_at";

#[laravel::input]
#[validate(authenticated)]
pub struct Renewal {
    #[validate(required, label = "attribute.password")]
    password: Password,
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
        if !hashing::verify(&form.password, Some(&user.password)).await {
            invalid!(password => lang::get!("The provided password is incorrect."));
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
pub async fn while_signed_in(auth: &Auth<User>, request: &Request, password: &Password) -> laravel::Result<()> {
    let Some(user) = auth.user().await?.filter(|user| hashing::needs_upgrade(&user.password)) else {
        return Ok(());
    };
    let session = request.session()?;
    let current = sessions::current_id(session);
    let remembered = match &current {
        Some(id) => sessions::find(user.id, id).await?.is_some_and(|row| row.remembered),
        None => false,
    };
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    let keep = Keep {
        session: current.as_deref(),
        device: device.as_deref(),
    };
    let Some(user) = hashing::renew(user, password, keep).await? else {
        invalid!(password => lang::get!("The provided password is incorrect."));
    };
    let confirmed = session.get::<serde_json::Value>(CONFIRMED_AT);
    // The session holds a mark of the old hash and would be refused from the next request on.
    auth.login(&user).remember(remembered).await?;
    if let Some(confirmed) = confirmed {
        session.put(CONFIRMED_AT, confirmed);
    }

    Ok(())
}
