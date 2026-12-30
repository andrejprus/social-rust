//! Backup addresses and a phone number of the signed-in account.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, ValidationRule, invalid};

use crate::domain::credentials::{self, Proof};
use crate::domain::registration::normalize_email;
use crate::models::{AccountContact, BACKUP_EMAIL, PHONE, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreContact {
    #[validate(email, label = "attribute.email")]
    email: Option<String>,
    #[validate(PhoneNumber, label = "attribute.contact")]
    phone: Option<String>,
}

/// E.164, however the digits were spaced.
pub struct PhoneNumber;

fn digits(typed: &str) -> String {
    typed.chars().filter(|c| !" -()".contains(*c)).collect()
}

impl ValidationRule for PhoneNumber {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(typed) if !credentials::is_phone(&digits(typed)) => {
                Err(field.reject(lang::get!("credentials.phone_format")))
            }
            _ => Ok(()),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Code {
    #[validate(required, label = "attribute.mail_code")]
    code: String,
}

/// Only an account whose own address is proved has other ways to reach it.
fn proved(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.email_verified_at.is_some(), 403)?;

    Ok(())
}

async fn owned(user: &User, id: u64) -> laravel::Result<AccountContact> {
    proved(user)?;
    let Some(contact) = credentials::find_contact(user.id, id).await? else {
        laravel::abort!(404);
    };

    Ok(contact)
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreContact>,
) -> laravel::Result<Redirect> {
    proved(&user)?;
    let status = if let Some(number) = form.phone {
        credentials::add_contact(&user, PHONE, &digits(&number)).await?;
        lang::get!("credentials.phone_saved")
    } else if let Some(email) = form.email {
        let email = normalize_email(&email);
        if email == user.email {
            invalid!(email => lang::get!("credentials.same_address"));
        }
        credentials::add_contact(&user, BACKUP_EMAIL, &email).await?;
        lang::get!("credentials.backup_added")
    } else {
        invalid!(email => lang::get!("credentials.email_needed"));
    };

    Ok(Redirect::back().with("status", status))
}

pub async fn resend(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    credentials::resend_code(&owned(&user, id).await?).await?;

    Ok(Redirect::back().with("status", lang::get!("credentials.code_resent")))
}

pub async fn verify(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    request: Request,
) -> laravel::Result<Redirect> {
    let contact = owned(&user, id).await?;
    let form: Code = request.validate().await?;
    match credentials::verify_contact(&user, &contact, &form.code).await? {
        Proof::Verified => Ok(Redirect::back().with("status", lang::get!("credentials.backup_verified"))),
        Proof::Wrong => invalid!(code => lang::get!("credentials.wrong_code")),
        Proof::Stale => invalid!(code => lang::get!("credentials.stale_code")),
    }
}

pub async fn primary(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let contact = owned(&user, id).await?;
    laravel::abort_unless(credentials::swap(&user, &contact).await?, 403)?;

    Ok(Redirect::back().with("status", lang::get!("credentials.started_old")))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let contact = owned(&user, id).await?;
    credentials::remove_contact(&user, contact).await?;

    Ok(Redirect::back().with("status", lang::get!("credentials.contact_removed")))
}
