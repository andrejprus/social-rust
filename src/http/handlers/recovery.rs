use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;

use crate::domain::password_reset;
use crate::domain::registration::normalize_email;

#[laravel::input]
#[validate(anyone)]
pub struct RecoveryForm {
    #[validate(required, email, max_length(255), label = "attribute.account_email")]
    account_email: String,
    #[validate(required, email, max_length(255), label = "attribute.contact_email")]
    contact_email: String,
    #[validate(required, min_length(10), max_length(1000), label = "attribute.recovery_details")]
    details: String,
}

pub async fn create() -> Page {
    inertia::render("Auth/AccountRecovery", props! {})
}

pub async fn store(Valid(form): Valid<RecoveryForm>) -> laravel::Result<Redirect> {
    let account_email = normalize_email(&form.account_email);
    let contact_email = normalize_email(&form.contact_email);
    password_reset::request_recovery(&account_email, &contact_email, &form.details).await?;

    Ok(Redirect::back().with("status", lang::get!("recovery.saved")))
}
