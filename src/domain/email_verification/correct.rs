//! Correcting a mistyped address before it was ever confirmed.

use laravel::db;
use laravel::model::update;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;

use super::issue::ADDRESS_CHANGED;
use super::request::{Command, Intent, Requested, correction_key, next_allowed, request};
use super::{VerificationIssue, address_mark, pending_passed, withdraw};
use crate::config::verification::VerificationConfig;
use crate::domain::registration::{newsletter, normalize_email};
use crate::domain::{credentials, password_reset};
use crate::models::User;

/// What a correction came to.
pub enum Corrected {
    /// The address is the new one and a letter to it is noted as due.
    Changed(Intent),
    /// This very correction was made before.
    Repeated,
    /// It is the address the account has.
    Same,
    /// No letter may be asked for yet, so nothing was changed.
    Wait,
    /// The address moved since the form was shown.
    Stale,
    Verified,
    /// The account is blocked or past its deadline.
    Closed,
    /// The address cannot be had; why is not said.
    Taken,
}

/// A taken address sends nothing and so starts no pause, yet the answer says it is taken: every
/// try is counted, in the same window as letters, before anything is looked up. One that could
/// change nothing yet, or repeats one that did, costs nothing.
async fn may_try(user_id: u64, version: i64, attempt: &str) -> laravel::Result<bool> {
    let key = correction_key(user_id, version, attempt);
    if VerificationIssue::query()
        .filter(VerificationIssue::request_key.eq(key))
        .exists()
        .await?
    {
        return Ok(true);
    }
    let now = laravel::now().timestamp();
    if next_allowed(user_id).await?.is_some_and(|until| until > now) {
        return Ok(false);
    }
    let config = laravel::config();
    let rules = config.section::<VerificationConfig>();
    let window = Limit::per(rules.window_letters, rules.window_minutes.minutes());

    Ok(rate_limit::attempt(&format!("address-correction:{user_id}"), window)
        .await?
        .is_ok())
}

/// Gives an unconfirmed account another address. The address, the end of everything sent to the
/// old one and the letter to the new one are stored together or not at all. The caller has seen a
/// fresh password.
pub async fn correct_address(user_id: u64, typed: &str, version: i64, attempt: &str) -> laravel::Result<Corrected> {
    let email = normalize_email(typed);
    if !may_try(user_id, version, attempt).await? {
        return Ok(Corrected::Wait);
    }
    db::transaction(async |_| {
        let mut user = User::find_or_fail(user_id).await?;
        let made = VerificationIssue::first_where(
            VerificationIssue::request_key.eq(correction_key(user_id, version, attempt)),
        )
        .await?;
        if let Some(issue) = made {
            // The same attempt with another address is another attempt.
            return Ok::<_, laravel::Error>(if issue.email_mark == address_mark(&email)? {
                Corrected::Repeated
            } else {
                Corrected::Stale
            });
        }
        if user.email_verified_at.is_some() {
            return Ok(Corrected::Verified);
        }
        if user.is_frozen() || pending_passed(&user) {
            return Ok(Corrected::Closed);
        }
        if user.email_version != version {
            return Ok(Corrected::Stale);
        }
        if email == user.email_key {
            return Ok(Corrected::Same);
        }
        // Asked before the change: an address must not move and leave no letter to confirm it.
        let now = laravel::now().timestamp();
        if next_allowed(user.id).await?.is_some_and(|until| until > now) {
            return Ok(Corrected::Wait);
        }
        let held = User::query()
            .filter(User::email_key.eq(email.clone()) & User::id.ne(user.id))
            .exists()
            .await?;
        if held || credentials::is_reserved(&email, Some(user.id)).await? {
            return Ok(Corrected::Taken);
        }
        // Through the model, which counts the version up.
        update!(user { email: &email }).await?;
        // Everything sent to the old address ends here, before the new letter is noted.
        withdraw(user.id, ADDRESS_CHANGED).await?;
        // News asked for was asked for that mailbox; it is not moved to another.
        newsletter::cancel(user.id).await?;
        password_reset::cancel_open(user.id).await?;
        credentials::cancel_open(user.id).await?;
        let command = Command::Correction {
            attempt: attempt.to_owned(),
            from: version,
        };
        match request(user.id, command).await? {
            Requested::Queued(intent) => Ok(Corrected::Changed(intent)),
            // Undoes the change: the checks above leave no honest way here.
            _ => Err(laravel::Error::msg("no letter could be noted for a corrected address")),
        }
    })
    .await
}
