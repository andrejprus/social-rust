use laravel::auth::{Auth, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel::validation::invalid;

use crate::http::handlers::feed;
use crate::http::handlers::password_renewal;
use crate::http::middleware::REPEAT;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(required, label = "attribute.password")]
    password: Password,
    /// From the authenticator, or a recovery code, where two-factor is on.
    code: Option<Password>,
}

#[laravel::auth::page(confirm_password)]
pub async fn show(Authenticated(user): Authenticated<User>) -> Page {
    inertia::render(
        "Auth/ConfirmPassword",
        props! { "needsCode" => user.two_factor.is_some() },
    )
}

pub async fn confirm(
    auth: Auth<User>,
    two_factor: TwoFactor<User>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    valid: ValidRequest<ConfirmPassword>,
) -> laravel::Result<Redirect> {
    let (form, request) = valid.into_parts();
    if user.two_factor.is_some() {
        // The password first, so that a wrong one never uses up a recovery code.
        if !auth.check_password(&form.password).await? {
            invalid!(password => lang::get!("The provided password is incorrect."));
        }
        let Some(code) = &form.code else {
            invalid!(code => lang::get!("session.code_required"));
        };
        two_factor.verify(&user, code).await?;
    }
    auth.confirm_password(&form.password).await?;
    // Verified and at hand: the moment to store it in the newer form, where that is due.
    password_renewal::while_signed_in(&auth, &request, &form.password).await?;

    let back = Redirect::intended(feed::show, ());

    Ok(match session.pull::<bool>(REPEAT) {
        Some(_) => back.with("status", lang::get!("session.repeat")),
        None => back,
    })
}
