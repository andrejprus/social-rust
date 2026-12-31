//! Confirming that an account owns its email address.

mod correct;
mod delivery;
pub mod flow;
mod issue;
mod purge;
mod record;
mod request;

use laravel::auth::events::EmailVerified;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use crate::domain::registration::newsletter;
use crate::models::User;

pub use correct::{Corrected, correct_address};
pub use delivery::{SendVerificationEmail, Sender, VerifyEmailAddress, sender};
pub use issue::{
    AccountEvent, EMAIL_VERIFIED, VerificationAttempt, VerificationIssue, VerificationIssueFactory, address_mark,
};
pub use purge::{Sweep, count_unverified, purge_unverified};
pub use record::{EmailVerification, EmailVerificationFactory};
pub use request::{
    Availability, Command, Intent, Requested, availability, latest, next_allowed, request, resend_wait, send_link,
    send_undelivered,
};

/// Tries of a confirmation against a writer that holds the database.
const CONFIRM_ATTEMPTS: u32 = 3;
const EVENT_BATCH: u64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Confirmed,
    /// Confirmed before, by this request's account.
    Already,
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

/// Confirms the address a letter was made for. One transaction takes the time, checks every
/// condition and changes the account only if it still stands as read, so that of any number of
/// requests one makes the change, and one event is noted for it.
pub async fn confirm(user: &User, issue: &VerificationIssue) -> laravel::Result<Confirmation> {
    let (id, letter) = (user.id, issue.id);
    let outcome = laravel::db::transaction_with_attempts(CONFIRM_ATTEMPTS, async |_| {
        let user = User::find_or_fail(id).await?;
        let Some(issue) = VerificationIssue::find(letter).await? else {
            return Ok::<_, laravel::Error>(Confirmation::Superseded);
        };
        match standing(&issue, &user)? {
            Standing::Open => {}
            Standing::Verified => return Ok(Confirmation::Already),
            Standing::Expired => return Ok(Confirmation::Expired),
            Standing::Revoked | Standing::Unavailable | Standing::RegistrationExpired => {
                return Ok(Confirmation::Superseded);
            }
        }
        // Taken here, after waiting for the right to write, and kept to the second everywhere.
        let now = Timestamp::from_second(laravel::now().timestamp().as_second())?;
        let changed = update!(
            User::query()
                .filter(User::id.eq(id))
                .filter(User::email_version.eq(issue.email_version))
                .filter(User::email_verified_at.is_null())
                .filter(User::frozen_until.is_null() | User::frozen_until.le(Some(now)))
                .filter(User::pending_until.is_null() | User::pending_until.gt(Some(now))) {
                email_verified_at: Some(now),
            }
        )
        .await?;
        if changed != 1 {
            return Ok(Confirmation::Superseded);
        }
        update!(
            VerificationIssue::query().filter(VerificationIssue::id.eq(letter)) {
                used_at: Some(now),
            }
        )
        .await?;
        delivery::cancel_waiting(id).await?;
        remember_first_verification(find_or_start(&user).await?.id, now).await?;
        // News asked for while registering starts only now, with the address shown to be theirs.
        newsletter::confirm(id).await?;
        create!(AccountEvent {
            event_id: laravel::str::random(32),
            kind: EMAIL_VERIFIED,
            user_id: id,
            email_version: issue.email_version,
            occurred_at: now,
        })
        .await?;

        Ok(Confirmation::Confirmed)
    })
    .await?;
    // The confirmation stands whether or not it is told now; the recovery tells it later.
    if outcome == Confirmation::Confirmed
        && let Err(error) = publish_events(Some(user.id)).await
    {
        tracing::warn!(user_id = user.id, %error, "a confirmation waits to be told");
    }

    Ok(outcome)
}

/// Tells the application of confirmations noted and not yet told: the account's, or all those
/// left behind by a request that stopped after storing them. A listener may hear one twice, never
/// none, and tells them apart by the account and its address.
pub async fn publish_events(user_id: Option<u64>) -> laravel::Result<u64> {
    let mut waiting = AccountEvent::query()
        .filter(AccountEvent::published_at.is_null())
        .filter(AccountEvent::kind.eq(EMAIL_VERIFIED))
        .order_by(AccountEvent::id)
        .limit(EVENT_BATCH);
    waiting = match user_id {
        Some(id) => waiting.filter(AccountEvent::user_id.eq(id)),
        // A request that has just stored one is telling it itself.
        None => waiting.filter(AccountEvent::occurred_at.lt(laravel::now().timestamp() - 1.minutes())),
    };
    let mut told = 0;
    for event in waiting.get().await?.into_iter() {
        if let Some(user) = User::find(event.user_id).await? {
            laravel::event::dispatch(EmailVerified { user }).await?;
        }
        update!(
            AccountEvent::query().filter(AccountEvent::id.eq(event.id)) {
                published_at: Some(laravel::now().timestamp()),
            }
        )
        .await?;
        told += 1;
    }

    Ok(told)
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

/// How far the newest letter to the present address got, in terms safe to show its owner.
pub async fn delivery_of(user: &User) -> laravel::Result<Option<&'static str>> {
    let latest = latest(user.id)
        .await?
        .filter(|issue| issue.email_version == user.email_version);

    Ok(latest.and_then(|issue| issue.delivery()))
}
