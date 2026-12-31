use laravel::auth::{Auth, TwoFactor};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel::validation::invalid;

use crate::domain::passwords::hashing;
use crate::domain::passwords::{ExistingPassword, Secret};
use crate::http::handlers::feed;
use crate::http::handlers::password_renewal;
use crate::http::middleware::REPEAT;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(ExistingPassword, label = "attribute.password")]
    password: Secret,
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
    // The password first, so that a wrong one never uses up a recovery code.
    if let Some(refused) = hashing::verify_present(&user, &form.password).await? {
        invalid!(password => refused.message());
    }
    if user.two_factor.is_some() {
        let Some(code) = &form.code else {
            invalid!(code => lang::get!("session.code_required"));
        };
        two_factor.verify(&user, code).await?;
    }
    // Verified and at hand: the moment to store it in the newer form, where that is due.
    password_renewal::while_signed_in(&auth, &request, &form.password).await?;
    password_renewal::note_confirmed(&session);

    let back = Redirect::intended(feed::show, ());

    Ok(match session.pull::<bool>(REPEAT) {
        Some(_) => back.with("status", lang::get!("session.repeat")),
        None => back,
    })
}
