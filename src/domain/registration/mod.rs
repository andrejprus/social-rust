//! Creating an account: what is accepted, and what is stored together with it.

use laravel::auth::events::Registered;
use laravel::hash::{self, Password};
use laravel::mail::{self, Mailable, Message};
use laravel::model::create;
use laravel::rate_limit::{self, Limit};
use laravel::time::civil::Date;
use laravel::validation::{Field, RuleError, ValidationRule};
use laravel::{db, lang};

use crate::domain::credentials;
use crate::domain::email_verification;
use crate::models::{AccountStatus, Audience, ConsentRecord, ProfileDraft, User};

mod destination;
mod email;
mod email_key;
mod name;
mod policy;

pub use destination::{RegistrationDestination, check_integrity, destination};
pub use email::{ADDRESS_BYTES, EmailAddress, EmailError, EmailRule, LOCAL_BYTES, normalize_email};
pub use email_key::{backfill_email_keys, email_key_collisions};
pub use name::{DisplayName, DisplayNameRule, NAME_CHARACTERS, NameError, has_visible_content};
pub use policy::{
    AgeRule, BirthDate, BirthDateError, EARLIEST_BIRTH_YEAR, age_rule, check_birth_date, parse_birth_date,
};

pub const TERMS_VERSION: &str = "2026-12-29";
pub const PRIVACY_VERSION: &str = "2026-12-29";
const TAKEN_ADDRESS_NOTES_PER_HOUR: u32 = 1;

/// Rejects text with nothing to see in it: spaces, control and other invisible characters.
pub struct VisibleText;

impl ValidationRule for VisibleText {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if !has_visible_content(value) => {
                Err(field.reject(laravel::lang::get!("validation_rule.visible_text")))
            }
            _ => Ok(()),
        }
    }
}

/// An address safe to show on the waiting screen: `a***@example.com`.
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => format!("{}***@{domain}", local.chars().take(1).collect::<String>()),
        None => "***".to_owned(),
    }
}

pub struct NewAccount<'a> {
    pub display_name: &'a DisplayName,
    pub email: &'a str,
    pub password: &'a Password,
    pub birth_date: Date,
    pub newsletter: bool,
}

/// Stores the account, its empty questionnaire and the accepted terms, all or nothing.
/// Send mail only after this returns.
pub async fn register(account: NewAccount<'_>) -> laravel::Result<User> {
    // Slow on purpose, so it is done before the database is held. A taken address costs the same.
    let password = hash::make(account.password).await?;

    db::transaction(async |_| {
        let user = create!(User {
            // The one name stands for all three until the owner splits it.
            first_name: account.display_name.as_str(),
            last_name: "",
            name: account.display_name.as_str(),
            email: account.email,
            password: password.clone(),
            birth_date: Some(account.birth_date),
            newsletter: account.newsletter,
            status: AccountStatus::PendingEmail,
            password_changed_at: Some(laravel::now().timestamp()),
        })
        .await?;
        create!(ProfileDraft {
            user_id: user.id,
            version: 1,
            first_name: Some(account.display_name.as_str().to_owned()),
            birth_date: Some(account.birth_date),
            locale: Some(lang::locale()),
            card_audience: Audience::Members.as_str(),
            bio_audience: Audience::Members.as_str(),
            birth_date_audience: Audience::OnlyMe.as_str(),
            gender_audience: Audience::OnlyMe.as_str(),
        })
        .await?;
        record_consent(user.id, "terms", TERMS_VERSION).await?;
        record_consent(user.id, "privacy", PRIVACY_VERSION).await?;
        // The record's time is when the newsletter was agreed to.
        if account.newsletter {
            record_consent(user.id, "newsletter", PRIVACY_VERSION).await?;
        }

        let user = User::find_or_fail(user.id).await?;
        // With the account or not at all, or an abandoned one would never be purged.
        email_verification::mark_registered(&user).await?;

        Ok(user)
    })
    .await
}

/// Registers and sends the confirmation link. A taken address ends the same way for the
/// caller, its owner being told instead, so that accounts cannot be probed. The new account is
/// returned for what follows it, never shown to the visitor.
pub async fn sign_up(account: NewAccount<'_>) -> laravel::Result<Option<User>> {
    let email = account.email;
    // An address somebody can still take back ends like a taken one, and costs the same.
    if credentials::is_reserved(email, None).await? {
        hash::make(account.password).await?;
        tell_owner(email).await?;
        return Ok(None);
    }
    match register(account).await {
        Ok(user) => {
            laravel::event::dispatch(Registered { user: user.clone() }).await?;
            email_verification::send_link(&user).await?;

            Ok(Some(user))
        }
        Err(error) if db::is_unique_violation(&error) => tell_owner(email).await.map(|()| None),
        Err(error) => Err(error),
    }
}

/// The consent to news by email, given later than at registration.
pub async fn record_newsletter(user_id: u64) -> laravel::Result<()> {
    record_consent(user_id, "newsletter", PRIVACY_VERSION).await
}

async fn record_consent(user_id: u64, document: &str, version: &str) -> laravel::Result<()> {
    create!(ConsentRecord {
        user_id: user_id,
        document: document,
        version: version,
    })
    .await?;

    Ok(())
}

/// Whether the terms changed since the account agreed to them. An account that never agreed to
/// any was not made by registration and is not asked.
pub async fn terms_are_due(user_id: u64) -> laravel::Result<bool> {
    let agreed = ConsentRecord::query()
        .filter(ConsentRecord::user_id.eq(user_id))
        .filter(ConsentRecord::document.eq("terms"))
        .get()
        .await?;

    Ok(!agreed.is_empty() && !agreed.iter().any(|record| record.version == TERMS_VERSION))
}

/// Records agreement to the terms and the privacy policy as they stand.
pub async fn accept_terms(user_id: u64) -> laravel::Result<()> {
    db::transaction(async |_| {
        for (document, version) in [("terms", TERMS_VERSION), ("privacy", PRIVACY_VERSION)] {
            let recorded = ConsentRecord::query()
                .filter(ConsentRecord::user_id.eq(user_id))
                .filter(ConsentRecord::document.eq(document))
                .filter(ConsentRecord::version.eq(version))
                .exists()
                .await?;
            if !recorded {
                record_consent(user_id, document, version).await?;
            }
        }

        Ok(())
    })
    .await
}

pub struct AccountExistsMail {
    pub login_url: String,
    pub reset_url: String,
}

impl Mailable for AccountExistsMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(lang::get!("mail.account_exists_subject"))
            .text(lang::get!(
                "mail.account_exists_text",
                url = self.login_url.clone(),
                reset = self.reset_url.clone()
            )))
    }
}

/// Tells the owner of a taken address that someone tried to register it, however often that
/// happens no more than once an hour. The note is queued, so the answer to the form neither
/// waits for the mail server nor fails with it.
pub async fn tell_owner(email: &str) -> laravel::Result<()> {
    let key = format!("account-exists:{}", email.to_lowercase());
    let limit = Limit::per_hour(TAKEN_ADDRESS_NOTES_PER_HOUR);
    if rate_limit::attempt(&key, limit).await?.is_err() {
        return Ok(());
    }

    // The configured origin, never the request's `Host`, which a stranger chooses.
    let origin = laravel::config().app.url.clone();
    mail::to(email)
        .queue(AccountExistsMail {
            login_url: format!("{origin}/login"),
            reset_url: format!("{origin}/forgot-password"),
        })
        .await?;

    Ok(())
}
