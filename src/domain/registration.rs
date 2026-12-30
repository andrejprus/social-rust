//! Creating an account: what is accepted, and what is stored together with it.

use laravel::auth::events::Registered;
use laravel::hash::{self, Password};
use laravel::mail::{self, Mailable, Message};
use laravel::model::create;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use laravel::validation::{Field, RuleError, ValidationRule};
use laravel::{db, lang};

use crate::domain::credentials;
use crate::domain::email_verification;
use crate::models::{AccountStatus, Audience, ConsentRecord, ProfileDraft, User};

pub const MINIMUM_AGE: i16 = 13;
pub const TERMS_VERSION: &str = "2026-12-29";
pub const PRIVACY_VERSION: &str = "2026-12-29";
const TAKEN_ADDRESS_NOTES_PER_HOUR: u32 = 1;

/// Rejects text made only of spaces, control or other invisible characters.
pub struct VisibleText;

impl ValidationRule for VisibleText {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if !has_visible_character(value) => {
                Err(field.reject(laravel::lang::get!("validation_rule.visible_text")))
            }
            _ => Ok(()),
        }
    }
}

pub fn has_visible_character(value: &str) -> bool {
    value.chars().any(|c| {
        !(c.is_whitespace()
            || c.is_control()
            || matches!(c,
                '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}'
                | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}' | '\u{2800}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}' | '\u{FFA0}' | '\u{E0000}'..='\u{E007F}'))
    })
}

/// The person must have had their `MINIMUM_AGE`th birthday.
pub struct MinimumAge;

impl ValidationRule for MinimumAge {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(born) = field
            .value
            .and_then(|value| value.as_str())
            .and_then(|value| value.parse::<Date>().ok())
        else {
            return Ok(());
        };
        if born.year() < 1900 {
            return Err(field.reject(laravel::lang::get!("validation_rule.birth_date_too_early")));
        }
        if old_enough(born, laravel::time::today()) {
            return Ok(());
        }

        Err(field.reject(laravel::lang::get!("validation_rule.minimum_age", age = MINIMUM_AGE)))
    }
}

pub fn old_enough(born: Date, today: Date) -> bool {
    today
        .checked_sub(MINIMUM_AGE.years())
        .is_ok_and(|latest| born <= latest)
}

/// Addresses differ by the part before `@` as written; only the domain ignores case.
pub fn normalize_email(email: &str) -> String {
    let email = email.trim();
    match email.rsplit_once('@') {
        Some((local, domain)) => format!("{local}@{}", domain.to_lowercase()),
        None => email.to_owned(),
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
    pub first_name: &'a str,
    pub last_name: &'a str,
    pub email: &'a str,
    pub password: &'a Password,
    pub birth_date: Date,
    pub gender: Option<String>,
    pub newsletter: bool,
}

/// Stores the account, its empty questionnaire and the accepted terms, all or nothing.
/// Send mail only after this returns.
pub async fn register(account: NewAccount<'_>) -> laravel::Result<User> {
    // Slow on purpose, so it is done before the database is held. A taken address costs the same.
    let password = hash::make(account.password).await?;

    db::transaction(async |_| {
        let user = create!(User {
            first_name: account.first_name,
            last_name: account.last_name,
            name: User::full_name(account.first_name, account.last_name),
            email: account.email,
            password: password.clone(),
            birth_date: Some(account.birth_date),
            gender: account.gender.clone(),
            newsletter: account.newsletter,
            status: AccountStatus::PendingEmail,
            password_changed_at: Some(laravel::now().timestamp()),
        })
        .await?;
        create!(ProfileDraft {
            user_id: user.id,
            version: 1,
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
