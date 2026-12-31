//! Creating an account: what is accepted, and what is stored together with it.

use laravel::auth::events::Registered;
use laravel::model::create;
use laravel::time::civil::Date;
use laravel::time::{Dates, ToSpan};
use laravel::validation::{Field, InvalidInput, RuleError, ValidationRule};
use laravel::{db, lang};

use crate::config::registration::RegistrationConfig;
use crate::config::verification::VerificationConfig;
use crate::domain::credentials;
use crate::domain::email_verification::{self, Command, Intent, Requested};
use crate::domain::invitations;
use crate::domain::legal;
use crate::domain::passwords::{Secret, hashing};
use crate::models::{AccountStatus, Audience, ConsentRecord, ProfileDraft, User};

mod destination;
mod email;
mod email_key;
mod name;
pub mod newsletter;
mod policy;
pub mod receipt;

pub use destination::{RegistrationDestination, check_integrity, destination};
pub use email::{ADDRESS_BYTES, EmailAddress, EmailError, EmailRule, LOCAL_BYTES, normalize_email};
pub use email_key::{backfill_email_keys, email_key_collisions};
pub use name::{DisplayName, DisplayNameRule, NAME_CHARACTERS, NameError, has_visible_content};
pub use policy::{
    AgeRule, BirthDate, BirthDateError, EARLIEST_BIRTH_YEAR, age_rule, check_birth_date, parse_birth_date,
};

const WRITE_ATTEMPTS: u32 = 3;

/// How a sign-up ended. A storage failure is the error: nothing was made then.
pub enum SignUp {
    Created(Box<User>),
    /// The address is taken or held: the visitor is told nothing of it.
    AlreadyExists,
    /// The account stands, and its confirmation is still to be handed to the queue.
    CommittedDeliveryPending(Box<User>),
}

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
    pub password: &'a Secret,
    pub birth_date: Date,
    /// The revision of the terms that was agreed to, and the language it was read in.
    pub terms_version: &'a str,
    pub terms_locale: &'a str,
    /// The offer of news by email that was asked for, if one was.
    pub news_offer: Option<&'a str>,
}

/// What goes with a sign-up beyond the account: stored with it, or noted when none is made.
#[derive(Default)]
pub struct Attached<'a> {
    /// The invitation the visitor came with, and the version of its code.
    pub invitation: Option<(u64, i64)>,
    /// The browser and the key of this sending of the form.
    pub attempt: Option<(&'a str, &'a str)>,
}

impl Attached<'_> {
    async fn remember(&self, email: &str) -> laravel::Result<()> {
        if let Some((guest, attempt)) = self.attempt {
            receipt::remember(guest, attempt, &receipt::receipt_mask(email)).await?;
        }

        Ok(())
    }
}

pub async fn register(account: NewAccount<'_>) -> laravel::Result<User> {
    Ok(register_with(account, &Attached::default()).await?.0)
}

/// Stores the account, its empty questionnaire, the accepted terms and the confirmation that is
/// to be mailed, all or nothing. The mail is sent from the returned intent, after this.
pub async fn register_with(
    account: NewAccount<'_>,
    attached: &Attached<'_>,
) -> laravel::Result<(User, Option<Intent>)> {
    // Slow on purpose, so it is done before the database is held. A taken address costs the same.
    let password = hashing::make(account.password).await?;

    // A writer that holds the database longer than a statement waits is tried again.
    db::transaction_with_attempts(WRITE_ATTEMPTS, async |_| {
        let user = create!(User {
            // The one name stands for all three until the owner splits it.
            first_name: account.display_name.as_str(),
            last_name: "",
            name: account.display_name.as_str(),
            email: account.email,
            password: password.clone(),
            birth_date: Some(account.birth_date),
            newsletter: false,
            status: AccountStatus::PendingEmail,
            password_changed_at: Some(laravel::now().timestamp()),
            pending_until: laravel::config()
                .section::<VerificationConfig>()
                .pending_days
                .map(|days| laravel::now().plus((24 * days).hours()).timestamp()),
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
        // Read again here: the account row holds the write lock, so no revision can be
        // published between this and the commit.
        if legal::current(legal::TERMS).await?.as_deref() != Some(account.terms_version) {
            return Err(stale_terms());
        }
        record_consent(
            user.id,
            legal::TERMS,
            account.terms_version,
            account.terms_locale,
            Some("registration"),
        )
        .await?;
        if let Some(privacy) = legal::current(legal::PRIVACY).await? {
            record_consent(
                user.id,
                legal::PRIVACY,
                &privacy,
                account.terms_locale,
                Some("registration"),
            )
            .await?;
        }
        if let Some(offer) = account.news_offer {
            newsletter::request(user.id, offer).await?;
        }

        let user = User::find_or_fail(user.id).await?;
        // With the account or not at all, or an abandoned one would never be purged.
        email_verification::mark_registered(&user).await?;
        let intent = match email_verification::request(user.id, Command::Registration).await? {
            Requested::Queued(intent) => Some(intent),
            _ => None,
        };
        if let Some((invitation, version)) = attached.invitation {
            invitations::claim(user.id, invitation, version).await?;
        }
        attached.remember(account.email).await?;

        Ok((user, intent))
    })
    .await
}

/// Registers and sends the confirmation link. A taken address, or one somebody can still take
/// back, ends the same way for the caller and changes nothing, so that accounts cannot be
/// probed. The new account is returned for what follows it, never shown to the visitor.
pub async fn sign_up(account: NewAccount<'_>, attached: Attached<'_>) -> laravel::Result<SignUp> {
    let email = account.email;
    if credentials::is_reserved(email, None).await? {
        // Costs the same as an account.
        hashing::make(account.password).await?;
        attached.remember(email).await?;
        return Ok(SignUp::AlreadyExists);
    }
    match register_with(account, &attached).await {
        Ok((user, intent)) => {
            // The account stands: whatever fails from here is recovered later, not reported.
            if let Err(error) = laravel::event::dispatch(Registered { user: user.clone() }).await {
                tracing::error!(user_id = user.id, %error, "a listener of a new account failed");
            }
            if let Some(intent) = intent
                && let Err(error) = intent.dispatch().await
            {
                tracing::warn!(user_id = user.id, %error, "the confirmation email waits to be sent");
                return Ok(SignUp::CommittedDeliveryPending(Box::new(user)));
            }

            Ok(SignUp::Created(Box::new(user)))
        }
        // Only a taken address is answered as one: any other clash is a failure.
        Err(error)
            if db::is_unique_violation(&error)
                && User::query()
                    .filter(User::email_key.eq(normalize_email(email)))
                    .exists()
                    .await? =>
        {
            attached.remember(email).await?;
            Ok(SignUp::AlreadyExists)
        }
        Err(error) => Err(error),
    }
}

/// The consent to news by email: the confirmed wish of registration, or a later choice.
pub async fn record_newsletter(user_id: u64) -> laravel::Result<()> {
    let config = laravel::config();
    let offer = &config.section::<RegistrationConfig>().marketing_offer;

    record_consent(user_id, "newsletter", offer, &lang::locale(), None).await
}

async fn record_consent(
    user_id: u64,
    document: &str,
    version: &str,
    locale: &str,
    channel: Option<&str>,
) -> laravel::Result<()> {
    create!(ConsentRecord {
        user_id: user_id,
        document: document,
        version: version,
        locale: Some(locale.to_owned()),
        channel: channel.map(str::to_owned),
        accepted_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

/// Said under the agreement when the text it was given to is no longer the one in force.
pub fn stale_terms() -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("terms_version", lang::get!("registration.terms_changed"));

    errors.into()
}

/// Whether the terms changed since the account agreed to them. An account that never agreed to
/// any was not made by registration and is not asked.
pub async fn terms_are_due(user_id: u64) -> laravel::Result<bool> {
    let Some(current) = legal::current(legal::TERMS).await? else {
        return Ok(false);
    };
    let agreed = ConsentRecord::query()
        .filter(ConsentRecord::user_id.eq(user_id))
        .filter(ConsentRecord::document.eq(legal::TERMS))
        .get()
        .await?;

    Ok(!agreed.is_empty() && !agreed.iter().any(|record| record.version == current))
}

/// Records agreement to the terms and the privacy policy as they stand.
pub async fn accept_terms(user_id: u64) -> laravel::Result<()> {
    db::transaction(async |_| {
        for document in [legal::TERMS, legal::PRIVACY] {
            let Some(version) = legal::current(document).await? else {
                continue;
            };
            let recorded = ConsentRecord::query()
                .filter(ConsentRecord::user_id.eq(user_id))
                .filter(ConsentRecord::document.eq(document))
                .filter(ConsentRecord::version.eq(&version))
                .exists()
                .await?;
            if !recorded {
                record_consent(user_id, document, &version, &lang::locale(), Some("reconsent")).await?;
            }
        }

        Ok(())
    })
    .await
}
