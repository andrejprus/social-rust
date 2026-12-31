//! Confirming that an account owns its email address.

use laravel::lang;

mod delivery;
mod purge;
mod record;

use laravel::auth::events::EmailVerified;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use crate::domain::lost_jobs::LOST_AFTER_MINUTES;
use crate::domain::registration::newsletter;
use crate::models::User;

use delivery::{PENDING, SENDING};
pub use delivery::{SendVerificationEmail, VerifyEmailAddress};
pub use purge::{count_unverified, purge_unverified};
pub use record::{EmailVerification, EmailVerificationFactory};

pub const LINK_MINUTES: i64 = 60;
pub const RESEND_SECONDS: i64 = 60;
const RESEND_BATCH: u64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    Confirmed,
    Expired,
    Superseded,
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
    send_link(user).await?;

    Ok(())
}

/// A link that is noted as due and not yet handed to the queue.
pub struct Intent {
    verification_id: u64,
    nonce: String,
}

impl Intent {
    pub async fn dispatch(self) -> laravel::Result<()> {
        SendVerificationEmail {
            verification_id: self.verification_id,
            nonce: self.nonce,
        }
        .dispatch()
        .await?;

        Ok(())
    }
}

/// Queues a link, unless one was sent moments ago. Returns whether it did.
pub async fn send_link(user: &User) -> laravel::Result<bool> {
    match prepare(user).await? {
        Some(intent) => intent.dispatch().await.map(|()| true),
        None => Ok(false),
    }
}

/// Notes that a link is due, unless one was sent moments ago. May belong in the transaction
/// that creates the account; dispatch only once that has committed.
pub async fn prepare(user: &User) -> laravel::Result<Option<Intent>> {
    if user.email_verified_at.is_some() {
        return Ok(None);
    }

    let mut record = find_or_start(user).await?;
    if record.email != user.email {
        update!(record {
            email: &user.email,
            nonce: laravel::str::random(40),
            sent_at: None::<Timestamp>,
        })
        .await?;
    }
    let now = laravel::now().timestamp();
    let cooled = laravel::now().minus(RESEND_SECONDS.seconds()).timestamp();
    let claim = EmailVerification::query().filter(EmailVerification::id.eq(record.id));
    // Claiming the send slot in one statement keeps simultaneous requests from sending twice.
    let claim = match record.sent_at {
        None => claim.filter(EmailVerification::sent_at.is_null()),
        Some(_) => claim.filter(EmailVerification::sent_at.lt(Some(cooled))),
    };
    let claimed = update!(claim {
        sent_at: now,
        queued_at: now,
        expires_at: laravel::now().plus(LINK_MINUTES.minutes()).timestamp(),
        failed_at: None::<Timestamp>,
        failure: None::<String>,
        state: Some(PENDING.to_owned()),
        claimed_until: None::<Timestamp>,
        attempts: 0_i64,
        locale: Some(lang::locale()),
    })
    .await?;

    Ok((claimed > 0).then_some(Intent {
        verification_id: record.id,
        nonce: record.nonce,
    }))
}

/// Asks again for confirmation emails that are still waiting: the job was lost, or never
/// queued. One that may have left already is not sent again.
pub async fn send_undelivered() -> laravel::Result<u64> {
    let now = laravel::now().timestamp();
    let waiting = EmailVerification::query()
        .filter(EmailVerification::queued_at.lt(Some(now - LOST_AFTER_MINUTES.minutes())))
        .limit(RESEND_BATCH)
        .get()
        .await?;
    let mut asked = 0;
    for record in waiting.into_iter() {
        if record.state.as_deref() == Some(SENDING) {
            if record.claimed_until.is_none_or(|until| until <= now) {
                delivery::give_up_unknown(record.id).await?;
            }
            continue;
        }
        let expires = if has_expired(&record) {
            Some(laravel::now().plus(LINK_MINUTES.minutes()).timestamp())
        } else {
            record.expires_at
        };
        update!(
            EmailVerification::query().filter(EmailVerification::id.eq(record.id)) {
                queued_at: Some(now),
                expires_at: expires,
            }
        )
        .await?;
        SendVerificationEmail {
            verification_id: record.id,
            nonce: record.nonce,
        }
        .dispatch()
        .await?;
        asked += 1;
    }

    Ok(asked)
}

/// Seconds until another link may be requested.
pub fn resend_wait(record: Option<&EmailVerification>) -> i64 {
    record.and_then(|record| record.sent_at).map_or(0, |sent| {
        let elapsed = laravel::now().timestamp().as_second() - sent.as_second();

        (RESEND_SECONDS - elapsed).clamp(0, RESEND_SECONDS)
    })
}

pub fn has_expired(record: &EmailVerification) -> bool {
    record
        .expires_at
        .is_some_and(|expires| expires <= laravel::now().timestamp())
}

/// Whether a link carrying `nonce` was made for the address the user has now.
pub fn is_current(record: &EmailVerification, user: &User, nonce: &str) -> bool {
    record.nonce == nonce && record.email == user.email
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
            nonce: laravel::str::random(40),
            sent_at: None::<Timestamp>,
            queued_at: None::<Timestamp>,
            expires_at: None::<Timestamp>,
        }
    )
    .await?;

    Ok(())
}

/// Confirms the address a link was made for. Only the request that actually changes the account
/// records the time and raises `EmailVerified`.
pub async fn confirm(user: &User, nonce: &str) -> laravel::Result<Confirmation> {
    let Some(record) = find(user).await? else {
        return Ok(Confirmation::Superseded);
    };
    // A block placed by the staff stands above a link that is still good.
    if !is_current(&record, user, nonce) || user.is_frozen() {
        return Ok(Confirmation::Superseded);
    }
    if user.email_verified_at.is_some() {
        return Ok(Confirmation::Confirmed);
    }
    if has_expired(&record) {
        return Ok(Confirmation::Expired);
    }

    let (id, email) = (user.id, user.email.clone());
    laravel::db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let changed = update!(
            User::query()
                .filter(User::id.eq(id))
                .filter(User::email.eq(email.clone()))
                .filter(User::email_verified_at.is_null()) {
                email_verified_at: now,
            }
        )
        .await?;
        let user = User::find_or_fail(id).await?;

        if changed == 0 {
            // Either another request confirmed it first, or the address changed meanwhile.
            let confirmed = user.email == email && user.email_verified_at.is_some();

            return Ok::<_, laravel::Error>(if confirmed {
                Confirmation::Confirmed
            } else {
                Confirmation::Superseded
            });
        }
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
