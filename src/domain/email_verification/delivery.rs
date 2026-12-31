//! Handing a confirmation letter to the mail server.

use laravel::config;
use laravel::lang;
use laravel::mail::{self, Mailable, Message};
use laravel::model::{create, update};
use laravel::queue::{Queueable, Refused, job};
use laravel::time::{Dates, Timestamp, ToSpan};
use laravel::view::{data, view};

use super::{Standing, VerificationAttempt, VerificationIssue, standing};
use crate::config::verification::VerificationConfig;
use crate::domain::legal;
use crate::http::handlers::verification;
use crate::mail::smtp::{SENDING_ID, SendError};
use crate::models::User;

pub(super) use super::issue::{CANCELLED, FAILED, PENDING, REFUSED, RETRY, SENDING, SENT, UNKNOWN};

/// How long one worker holds a letter.
const CLAIM_MINUTES: i64 = 5;

/// Stops the letters of an account that no worker has taken up.
pub(super) async fn cancel_waiting(user_id: u64) -> laravel::Result<()> {
    update!(
        VerificationIssue::query()
            .filter(VerificationIssue::user_id.eq(user_id))
            .filter(VerificationIssue::state.is_in([PENDING, RETRY])) {
            state: CANCELLED.to_owned(),
            queued_at: None::<Timestamp>,
        }
    )
    .await?;

    Ok(())
}

/// Records how a try ended, unless a later try has taken the letter over meanwhile.
pub(super) async fn settle(id: u64, attempts: i64, state: &str, failure: Option<&str>) -> laravel::Result<()> {
    let waiting = state == RETRY;
    update!(
        VerificationIssue::query()
            .filter(VerificationIssue::id.eq(id))
            .filter(VerificationIssue::attempts.eq(attempts)) {
            state: state.to_owned(),
            claimed_until: None::<Timestamp>,
            queued_at: waiting.then(|| laravel::now().timestamp()),
            failed_at: matches!(state, FAILED | REFUSED | UNKNOWN).then(|| laravel::now().timestamp()),
            failure: failure.map(str::to_owned),
        }
    )
    .await?;

    Ok(())
}

/// Notes what one try came to; never the server's words.
async fn note(
    issue_id: u64,
    number: i64,
    category: &str,
    code: Option<u16>,
    attempted_at: Timestamp,
    retry_at: Option<Timestamp>,
) -> laravel::Result<()> {
    let seen = VerificationAttempt::query()
        .filter(VerificationAttempt::issue_id.eq(issue_id))
        .filter(VerificationAttempt::number.eq(number));
    if seen.first().await?.is_none() {
        create!(VerificationAttempt {
            issue_id: issue_id,
            number: number,
            category: category,
            code: code.map(i64::from),
            attempted_at: attempted_at,
            recorded_at: laravel::now().timestamp(),
            retry_at: retry_at,
        })
        .await?;
    }

    Ok(())
}

/// A worker that held a letter and never said what came of it: whether it left is not known.
pub(super) async fn give_up_unknown(issue: &VerificationIssue) -> laravel::Result<()> {
    note(
        issue.id,
        issue.attempts,
        UNKNOWN,
        None,
        issue.claimed_until.unwrap_or_else(|| laravel::now().timestamp()),
        None,
    )
    .await?;

    settle(issue.id, issue.attempts, UNKNOWN, Some(UNKNOWN)).await
}

pub struct VerifyEmailAddress {
    pub url: String,
    pub minutes: i64,
    /// The same for every attempt at one letter, so that a repeat can be recognized.
    pub message_id: String,
}

impl Mailable for VerifyEmailAddress {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(lang::get!("mail.verify_subject"))
            .view(view(
                "mail.verify-email",
                data! { url => self.url.clone(), minutes => self.minutes },
            ))
            .header(SENDING_ID, self.message_id.clone()))
    }
}

/// Made of the letter's own id, without repeating it.
fn message_id(issue: &VerificationIssue) -> String {
    let mark = &legal::checksum(&issue.public_id)[..32];
    let origin = config().app.url.clone();
    let host = origin.split("//").last().unwrap_or("localhost");
    let host = host.split(['/', ':']).next().unwrap_or("localhost");

    format!("<verify.{mark}@{host}>")
}

/// The link of a letter. It is signed for the address the portal is configured with: none is
/// made for an origin a request merely named, and none in clear text in production.
fn link(issue: &VerificationIssue, expires: Timestamp) -> laravel::Result<Option<String>> {
    let app = &config().app;
    let base = format!("{}/", app.url.trim_end_matches('/'));
    if app.env.is_production() && !base.starts_with("https://") {
        return Ok(None);
    }
    let url = laravel::url::temporary_signed_route(
        verification::preview,
        expires,
        (issue.public_id.clone(), issue.link_hash()),
    )?;

    Ok(url.starts_with(&base).then_some(url))
}

/// Holds no link: it is signed when the letter is sent, so none sits in the queue.
#[derive(Queueable)]
pub struct SendVerificationEmail {
    pub issue_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl SendVerificationEmail {
    async fn handle(self) -> laravel::Result<()> {
        let Some(issue) = VerificationIssue::find(self.issue_id).await? else {
            return Ok(());
        };
        let now = Timestamp::from_second(laravel::now().timestamp().as_second())?;
        match issue.state.as_str() {
            PENDING | RETRY => {}
            SENDING => {
                // Another worker holds it, or died holding it.
                if issue.claimed_until.is_none_or(|until| until <= now) {
                    give_up_unknown(&issue).await?;
                }
                return Ok(());
            }
            _ => return Ok(()),
        }
        let Some(user) = User::find(issue.user_id).await? else {
            return Ok(());
        };
        // A letter not prepared yet has no time to be out of.
        let standing = standing(&issue, &user)?;
        let fresh = standing == Standing::Expired && issue.expires_at.is_none();
        if standing != Standing::Open && !fresh {
            let (state, failure) = match standing {
                Standing::Expired => (FAILED, Some("expired")),
                _ => (CANCELLED, None),
            };
            return settle(issue.id, issue.attempts, state, failure).await;
        }
        // Fixed at the first try; later tries send the same link with the same end.
        let issued = issue.issued_at.unwrap_or(now);
        let expires = match issue.expires_at {
            Some(expires) => expires,
            None => {
                let full = issued + config().section::<VerificationConfig>().link_minutes.minutes();
                match user.pending_until {
                    Some(until) => full.min(Timestamp::from_second(until.as_second())?),
                    None => full,
                }
            }
        };
        if expires <= now {
            return settle(issue.id, issue.attempts, FAILED, Some("expired")).await;
        }
        let attempt = issue.attempts + 1;
        // Two workers that read the same count: only one of them moves it on.
        let claimed = update!(
            VerificationIssue::query()
                .filter(VerificationIssue::id.eq(issue.id))
                .filter(VerificationIssue::attempts.eq(issue.attempts))
                .filter(VerificationIssue::state.is_in([PENDING, RETRY])) {
                attempts: attempt,
                state: SENDING.to_owned(),
                claimed_until: Some(laravel::now().plus(CLAIM_MINUTES.minutes()).timestamp()),
                issued_at: Some(issued),
                expires_at: Some(expires),
            }
        )
        .await?;
        if claimed == 0 {
            return Ok(());
        }
        let Some(url) = link(&issue, expires)? else {
            tracing::error!(
                issue_id = issue.id,
                "no trusted address to make a confirmation link with"
            );
            return settle(issue.id, attempt, FAILED, Some("configuration")).await;
        };

        let locale = issue.locale.clone().unwrap_or_else(lang::locale);
        let left = expires.as_second() - now.as_second();
        let sent = mail::to(&user)
            .locale(locale)
            .send(VerifyEmailAddress {
                url,
                minutes: left.div_euclid(60) + i64::from(left.rem_euclid(60) > 0),
                message_id: message_id(&issue),
            })
            .await;
        match sent {
            Ok(sent) => {
                note(issue.id, attempt, "accepted", None, now, None).await?;
                update!(
                    VerificationIssue::query()
                        .filter(VerificationIssue::id.eq(issue.id))
                        .filter(VerificationIssue::attempts.eq(attempt)) {
                        state: SENT.to_owned(),
                        provider_id: sent.id().map(str::to_owned),
                        claimed_until: None::<Timestamp>,
                        queued_at: None::<Timestamp>,
                        delivered_at: Some(laravel::now().timestamp()),
                        failed_at: None::<Timestamp>,
                        failure: None::<String>,
                    }
                )
                .await?;

                Ok(())
            }
            // A refusal is final, and what may have left is not sent a second time on its own.
            // Neither is stored in the server's words.
            Err(error) => match error.downcast_ref::<SendError>() {
                Some(SendError::Permanent(code)) => {
                    note(issue.id, attempt, "refused", Some(*code), now, None).await?;
                    settle(issue.id, attempt, REFUSED, Some("refused")).await
                }
                Some(SendError::Unknown) => {
                    note(issue.id, attempt, UNKNOWN, None, now, None).await?;
                    settle(issue.id, attempt, UNKNOWN, Some(UNKNOWN)).await
                }
                _ if error.is::<Refused>() => {
                    note(issue.id, attempt, "refused", None, now, None).await?;
                    settle(issue.id, attempt, REFUSED, Some("refused")).await
                }
                passing => {
                    let code = match passing {
                        Some(SendError::Temporary(code)) => Some(*code),
                        _ => None,
                    };
                    let pause = if attempt == 1 { 10.seconds() } else { 1.minutes() };
                    note(issue.id, attempt, "deferred", code, now, Some(now + pause)).await?;
                    settle(issue.id, attempt, RETRY, Some("unavailable")).await?;
                    Err(error)
                }
            },
        }
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        // A letter still marked as being sent is left to the recovery, which calls it unknown.
        update!(
            VerificationIssue::query()
                .filter(VerificationIssue::id.eq(self.issue_id))
                .filter(VerificationIssue::state.is_in([PENDING, RETRY])) {
                state: FAILED.to_owned(),
                queued_at: None::<Timestamp>,
                claimed_until: None::<Timestamp>,
                failed_at: Some(laravel::now().timestamp()),
                failure: Some("unavailable".to_owned()),
            }
        )
        .await?;

        Ok(())
    }
}
