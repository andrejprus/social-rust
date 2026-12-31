//! Asking for a confirmation letter, and how often it may be asked.

use laravel::config;
use laravel::lang;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use super::delivery::{self, FAILED, PENDING, RETRY, SENDING, SendVerificationEmail};
use super::{VerificationIssue, address_mark, find_or_start, pending_passed};
use crate::config::verification::VerificationConfig;
use crate::domain::lost_jobs::LOST_AFTER_MINUTES;
use crate::models::User;

const RECOVERY_BATCH: u64 = 100;

/// Why a letter is asked for. Each names itself, so that a repeat of it makes no second letter.
pub enum Command {
    Registration,
    /// The owner asked again: the id of this press, and the version of the address their screen
    /// showed.
    Resend {
        attempt: String,
        version: i64,
    },
    /// The address was corrected, from the version the owner's form showed.
    Correction {
        attempt: String,
        from: i64,
    },
}

impl Command {
    fn key(&self, user: &User) -> String {
        match self {
            Self::Registration => format!("registration:{}", user.id),
            Self::Resend { attempt, version } => format!("resend:{}:{version}:{attempt}", user.id),
            Self::Correction { attempt, from } => correction_key(user.id, *from, attempt),
        }
    }
}

pub(super) fn correction_key(user_id: u64, from: i64, attempt: &str) -> String {
    format!("correction:{user_id}:{from}:{attempt}")
}

/// What asking came to.
pub enum Requested {
    /// A letter is noted as due.
    Queued(Intent),
    /// This very command was taken before.
    Repeated,
    /// Too soon after the last letter, or too many of late.
    Wait(Timestamp),
    Verified,
    /// The account is blocked or past its deadline.
    Closed,
    /// The address is no longer the one the asking screen showed.
    Changed,
}

/// A letter that is noted as due and not yet handed to the queue.
pub struct Intent {
    issue_id: u64,
}

impl Intent {
    pub async fn dispatch(self) -> laravel::Result<()> {
        SendVerificationEmail {
            issue_id: self.issue_id,
        }
        .dispatch()
        .await?;

        Ok(())
    }
}

/// Notes that a letter is due. One transaction reads the account, counts its letters and writes,
/// so simultaneous requests cannot pass the limit together. It may belong in the transaction
/// that creates the account; dispatch only once that has committed.
pub async fn request(user_id: u64, command: Command) -> laravel::Result<Requested> {
    laravel::db::transaction(async |_| {
        let user = User::find_or_fail(user_id).await?;
        if user.email_verified_at.is_some() {
            return Ok::<_, laravel::Error>(Requested::Verified);
        }
        if user.is_frozen() || pending_passed(&user) {
            return Ok(Requested::Closed);
        }
        let key = command.key(&user);
        if VerificationIssue::first_where(VerificationIssue::request_key.eq(key.clone()))
            .await?
            .is_some()
        {
            return Ok(Requested::Repeated);
        }
        if matches!(&command, Command::Resend { version, .. } if *version != user.email_version) {
            return Ok(Requested::Changed);
        }
        let now = laravel::now().timestamp();
        if let Some(until) = next_allowed(user.id).await?.filter(|until| *until > now) {
            return Ok(Requested::Wait(until));
        }
        let mut record = find_or_start(&user).await?;
        if record.email != user.email {
            update!(record { email: &user.email }).await?;
        }
        // A letter that has not left yet gives way to this one.
        delivery::cancel_waiting(user.id).await?;
        let issue = create!(VerificationIssue {
            public_id: laravel::str::random(32),
            user_id: user.id,
            email_version: user.email_version,
            email_mark: address_mark(&user.email_key)?,
            request_key: key,
            requested_at: now,
            locale: Some(lang::locale()),
            state: PENDING,
            attempts: 0_i64,
            queued_at: Some(now),
        })
        .await?;

        Ok(Requested::Queued(Intent { issue_id: issue.id }))
    })
    .await
}

/// Queues a new letter if the limits allow one now. Returns whether it did.
pub async fn send_link(user: &User) -> laravel::Result<bool> {
    let command = Command::Resend {
        attempt: laravel::str::random(32),
        version: user.email_version,
    };
    match request(user.id, command).await? {
        Requested::Queued(intent) => intent.dispatch().await.map(|()| true),
        _ => Ok(false),
    }
}

/// The newest letter asked for.
pub async fn latest(user_id: u64) -> laravel::Result<Option<VerificationIssue>> {
    VerificationIssue::query()
        .filter(VerificationIssue::user_id.eq(user_id))
        .order_by(VerificationIssue::id.desc())
        .first()
        .await
}

/// The moment from which the next letter may be asked for; none if no letter was ever sent. A
/// pause after each letter, and no more than a set number within a sliding window.
pub async fn next_allowed(user_id: u64) -> laravel::Result<Option<Timestamp>> {
    let config = config();
    let rules = config.section::<VerificationConfig>();
    let letters = VerificationIssue::query()
        .filter(VerificationIssue::user_id.eq(user_id))
        .order_by(VerificationIssue::id.desc())
        .limit(u64::from(rules.window_letters))
        .get()
        .await?;
    let letters: Vec<_> = letters.into_iter().map(|issue| issue.requested_at).collect();
    let Some(last) = letters.first() else {
        return Ok(None);
    };
    let paused = *last + rules.resend_seconds.seconds();
    let windowed = letters
        .get(rules.window_letters.saturating_sub(1) as usize)
        .map(|oldest| *oldest + rules.window_minutes.minutes());

    Ok(Some(windowed.map_or(paused, |windowed| windowed.max(paused))))
}

/// Whole seconds until another letter may be asked for.
pub async fn resend_wait(user_id: u64) -> laravel::Result<i64> {
    let now = laravel::now().timestamp();

    Ok(next_allowed(user_id)
        .await?
        .map_or(0, |until| {
            let millis = until.as_millisecond() - now.as_millisecond();

            millis.div_euclid(1000) + i64::from(millis.rem_euclid(1000) > 0)
        })
        .max(0))
}

/// Asks again for letters that are still waiting: the job was lost, or never queued. One that
/// may have left already is not sent again, and none gets more time than it had.
pub async fn send_undelivered() -> laravel::Result<u64> {
    let now = laravel::now().timestamp();
    let waiting = VerificationIssue::query()
        .filter(VerificationIssue::queued_at.lt(Some(now - LOST_AFTER_MINUTES.minutes())))
        .filter(VerificationIssue::state.is_in([PENDING, RETRY, SENDING]))
        .limit(RECOVERY_BATCH)
        .get()
        .await?;
    let mut asked = 0;
    for issue in waiting.into_iter() {
        if issue.state == SENDING {
            if issue.claimed_until.is_none_or(|until| until <= now) {
                delivery::give_up_unknown(&issue).await?;
            }
            continue;
        }
        if issue.expires_at.is_some() && issue.has_expired() {
            delivery::settle(issue.id, issue.attempts, FAILED, Some("expired")).await?;
            continue;
        }
        // Only as it was read: a letter sent or cancelled meanwhile is left as it is.
        let still = update!(
            VerificationIssue::query()
                .filter(VerificationIssue::id.eq(issue.id))
                .filter(VerificationIssue::state.eq(issue.state.clone()))
                .filter(VerificationIssue::attempts.eq(issue.attempts)) {
                queued_at: Some(now),
            }
        )
        .await?;
        if still == 0 {
            continue;
        }
        SendVerificationEmail { issue_id: issue.id }.dispatch().await?;
        asked += 1;
    }

    Ok(asked)
}

/// Whether the owner may ask for a letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Now,
    /// After the given moment.
    Later(Timestamp),
    /// The registration runs out before the pause does, or has run out.
    Never,
    Blocked,
}

pub async fn availability(user: &User) -> laravel::Result<Availability> {
    if user.is_frozen() {
        return Ok(Availability::Blocked);
    }
    if pending_passed(user) {
        return Ok(Availability::Never);
    }
    let now = laravel::now().timestamp();

    Ok(match next_allowed(user.id).await?.filter(|until| *until > now) {
        Some(until) if user.pending_until.is_some_and(|deadline| deadline <= until) => Availability::Never,
        Some(until) => Availability::Later(until),
        None => Availability::Now,
    })
}
