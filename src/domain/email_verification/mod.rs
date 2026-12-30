//! Confirming that an account owns its email address.

mod delivery;
mod purge;
mod record;

use laravel::auth::events::EmailVerified;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use crate::domain::lost_jobs::LOST_AFTER_MINUTES;
use crate::domain::notifications::{self, About, Kind};
use crate::models::User;

pub use delivery::{SendVerificationEmail, VerifyEmailAddress};
pub use purge::purge_unverified;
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

/// Queues a link, unless one was sent moments ago. Returns whether it did.
pub async fn send_link(user: &User) -> laravel::Result<bool> {
    if user.email_verified_at.is_some() {
        return Ok(false);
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
    })
    .await?;

    if claimed == 0 {
        return Ok(false);
    }

    SendVerificationEmail {
        verification_id: record.id,
        nonce: record.nonce,
    }
    .dispatch()
    .await?;

    Ok(true)
}

/// Asks again for confirmation emails whose job never ran. Only an email that was asked for
/// within the hour and has not left, to an address that is still unconfirmed.
pub async fn send_undelivered() -> laravel::Result<u64> {
    let now = laravel::now().timestamp();
    let waiting = EmailVerification::query()
        .filter(EmailVerification::queued_at.lt(Some(now - LOST_AFTER_MINUTES.minutes())))
        .filter(EmailVerification::sent_at.gt(Some(now - LINK_MINUTES.minutes())))
        .limit(RESEND_BATCH)
        .get()
        .await?;
    let mut asked = 0;
    for record in waiting.into_iter() {
        update!(
            EmailVerification::query().filter(EmailVerification::id.eq(record.id)) {
                queued_at: now,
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

/// Gives the account a new address, which voids earlier links and needs confirming.
pub async fn change_address(user: &mut User, email: &str) -> laravel::Result<()> {
    let record = find_or_start(user).await?;

    laravel::db::transaction(async |_| {
        if let Some(verified_at) = user.email_verified_at {
            remember_first_verification(record.id, verified_at).await?;
        }
        update!(user {
            email: email,
            email_verified_at: None::<Timestamp>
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

        let key = format!("email_changed:{}", laravel::str::random(16));
        notifications::security(user.id, Kind::EmailChanged, key, About::Account(user.id)).await?;

        Ok::<_, laravel::Error>(())
    })
    .await?;

    send_link(user).await?;

    Ok(())
}

/// Confirms the address a link was made for. Only the request that actually changes the account
/// records the time and raises `EmailVerified`.
pub async fn confirm(user: &User, nonce: &str) -> laravel::Result<Confirmation> {
    let Some(record) = find(user).await? else {
        return Ok(Confirmation::Superseded);
    };
    if !is_current(&record, user, nonce) {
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
