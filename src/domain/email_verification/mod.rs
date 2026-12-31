//! Confirming that an account owns its email address.

mod delivery;
mod issue;
mod purge;
mod record;
mod request;

use laravel::auth::events::EmailVerified;
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::domain::registration::newsletter;
use crate::models::User;

pub use delivery::{SendVerificationEmail, VerifyEmailAddress};
pub use issue::{
    AccountEvent, EMAIL_VERIFIED, VerificationAttempt, VerificationIssue, VerificationIssueFactory, address_mark,
};
pub use purge::{count_unverified, purge_unverified};
pub use record::{EmailVerification, EmailVerificationFactory};
pub use request::{
    Command, Intent, Requested, latest, next_allowed, request, resend_wait, send_link, send_undelivered,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Confirmed,
    Expired,
    Superseded,
}

/// Where a letter stands for the account that holds it. Sending, the page it opens and the
/// confirmation all ask this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Open,
    /// The address it was made for is confirmed already.
    Verified,
    Expired,
    /// Withdrawn, or made for an address the account no longer has.
    Revoked,
    /// The account's deadline for confirming passed.
    RegistrationExpired,
    /// The account is blocked.
    Unavailable,
}

pub fn standing(issue: &VerificationIssue, user: &User) -> laravel::Result<Standing> {
    Ok(if issue.revoked_at.is_some() || !issue.fits(user)? {
        Standing::Revoked
    } else if user.email_verified_at.is_some() {
        Standing::Verified
    } else if user.is_frozen() {
        Standing::Unavailable
    } else if pending_passed(user) {
        Standing::RegistrationExpired
    } else if issue.expires_at.is_none() || issue.has_expired() {
        Standing::Expired
    } else {
        Standing::Open
    })
}

/// Whether the deadline for confirming a new registration has passed.
pub fn pending_passed(user: &User) -> bool {
    user.email_verified_at.is_none()
        && user
            .pending_until
            .is_some_and(|until| until <= laravel::now().timestamp())
}

/// Unconfirmed accounts may not publish anything others can see.
pub fn ensure_can_publish(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.email_verified_at.is_some(), 403)?;

    Ok(())
}

pub async fn find(user: &User) -> laravel::Result<Option<EmailVerification>> {
    EmailVerification::first_where(EmailVerification::user_id.eq(user.id)).await
}

async fn find_or_start(user: &User) -> laravel::Result<EmailVerification> {
    EmailVerification::first_or_create(
        EmailVerification::user_id.eq(user.id),
        create!(EmailVerification {
            user_id: user.id,
            email: &user.email,
            nonce: laravel::str::random(40),
            attempts: 0_i64,
        }),
    )
    .await
}

/// Marks an account as made by registration, so that the purge removes it if its address is
/// never confirmed. Belongs in the transaction that creates the account.
pub async fn mark_registered(user: &User) -> laravel::Result<()> {
    let mut record = find_or_start(user).await?;
    update!(record {
        registered_at: laravel::now().timestamp()
    })
    .await
}

/// Marks the account and sends its first link.
pub async fn register(user: &User) -> laravel::Result<()> {
    mark_registered(user).await?;
    if let Requested::Queued(intent) = request(user.id, Command::Registration).await? {
        intent.dispatch().await?;
    }

    Ok(())
}

/// Voids the letters an account was sent that have not confirmed anything.
async fn withdraw(user_id: u64, reason: &str) -> laravel::Result<()> {
    update!(
        VerificationIssue::query()
            .filter(VerificationIssue::user_id.eq(user_id))
            .filter(VerificationIssue::used_at.is_null())
            .filter(VerificationIssue::revoked_at.is_null()) {
            revoked_at: Some(laravel::now().timestamp()),
            revoked_reason: Some(reason.to_owned()),
        }
    )
    .await?;
    delivery::cancel_waiting(user_id).await
}

/// Makes an address the account has just proved its login, which voids earlier links. Belongs
/// in the transaction that completes the change.
pub async fn replace_address(user: &mut User, email: &str) -> laravel::Result<()> {
    let record = find_or_start(user).await?;
    let now = laravel::now().timestamp();

    // Without it the purge of abandoned sign-ups would take the account.
    remember_first_verification(record.id, user.email_verified_at.unwrap_or(now)).await?;
    update!(user {
        email: email,
        email_verified_at: Some(now)
    })
    .await?;
    update!(
        EmailVerification::query().filter(EmailVerification::id.eq(record.id)) {
            email: email,
        }
    )
    .await?;
    withdraw(user.id, issue::ADDRESS_CHANGED).await
}

/// Confirms the address a letter was made for. Only the request that actually changes the
/// account records the time and raises `EmailVerified`.
pub async fn confirm(user: &User, issue: &VerificationIssue) -> laravel::Result<Confirmation> {
    match standing(issue, user)? {
        Standing::Open => {}
        Standing::Verified => return Ok(Confirmation::Confirmed),
        Standing::Expired => return Ok(Confirmation::Expired),
        Standing::Revoked | Standing::Unavailable | Standing::RegistrationExpired => {
            return Ok(Confirmation::Superseded);
        }
    }

    let record = find_or_start(user).await?;
    let (id, version, letter) = (user.id, user.email_version, issue.id);
    laravel::db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let changed = update!(
            User::query()
                .filter(User::id.eq(id))
                .filter(User::email_version.eq(version))
                .filter(User::email_verified_at.is_null()) {
                email_verified_at: now,
            }
        )
        .await?;
        let user = User::find_or_fail(id).await?;

        if changed == 0 {
            // Either another request confirmed it first, or the address changed meanwhile.
            let confirmed = user.email_version == version && user.email_verified_at.is_some();

            return Ok::<_, laravel::Error>(if confirmed {
                Confirmation::Confirmed
            } else {
                Confirmation::Superseded
            });
        }
        update!(
            VerificationIssue::query().filter(VerificationIssue::id.eq(letter)) {
                used_at: Some(now),
            }
        )
        .await?;
        delivery::cancel_waiting(id).await?;
        remember_first_verification(record.id, now).await?;
        // News asked for while registering starts only now, with the address shown to be theirs.
        newsletter::confirm(user.id).await?;
        laravel::event::dispatch(EmailVerified { user }).await?;

        Ok(Confirmation::Confirmed)
    })
    .await
}

async fn remember_first_verification(record: u64, at: Timestamp) -> laravel::Result<()> {
    update!(
        EmailVerification::query()
            .filter(EmailVerification::id.eq(record))
            .filter(EmailVerification::first_verified_at.is_null()) {
            first_verified_at: at,
        }
    )
    .await?;

    Ok(())
}
