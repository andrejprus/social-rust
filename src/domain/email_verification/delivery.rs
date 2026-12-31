use laravel::lang;
use laravel::mail::{self, Mailable, Message};
use laravel::model::update;
use laravel::queue::{Queueable, Refused, job};
use laravel::time::{Dates, Timestamp, ToSpan};
use laravel::view::{data, view};

use super::{EmailVerification, LINK_MINUTES, has_expired};
use crate::domain::legal;
use crate::http::handlers::verification;
use crate::mail::smtp::SENDING_ID;
use crate::models::User;

/// Waiting for a worker.
pub(super) const PENDING: &str = "pending";
/// A worker is talking to the mail server.
pub(super) const SENDING: &str = "sending";
const SENT: &str = "sent";
/// The mail server could not be reached; the job tries again.
const RETRY: &str = "retry";
const FAILED: &str = "failed";
/// Whether it left is not known: only the owner asking again sends another.
const UNKNOWN: &str = "unknown";
const CANCELLED: &str = "cancelled";

/// How long one worker holds an email.
const CLAIM_MINUTES: i64 = 5;

pub(super) async fn give_up_unknown(id: u64) -> laravel::Result<()> {
    update!(EmailVerification::query().filter(EmailVerification::id.eq(id)) {
        state: Some(UNKNOWN.to_owned()),
        queued_at: None::<Timestamp>,
        claimed_until: None::<Timestamp>,
        failed_at: Some(laravel::now().timestamp()),
        failure: Some(UNKNOWN.to_owned()),
    })
    .await?;

    Ok(())
}

async fn settle(id: u64, state: &str, failure: Option<&str>) -> laravel::Result<()> {
    let waiting = state == RETRY;
    update!(EmailVerification::query().filter(EmailVerification::id.eq(id)) {
        state: Some(state.to_owned()),
        claimed_until: None::<Timestamp>,
        queued_at: waiting.then(|| laravel::now().timestamp()),
        failed_at: (state == FAILED).then(|| laravel::now().timestamp()),
        failure: failure.map(str::to_owned),
    })
    .await?;

    Ok(())
}

pub struct VerifyEmailAddress {
    pub url: String,
    pub minutes: i64,
    /// The same for every attempt at one link, so that a repeat can be recognized.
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

/// Made of the link's own mark, without repeating it.
fn message_id(record: &EmailVerification) -> String {
    let mark = &legal::checksum(&record.nonce)[..32];
    let origin = laravel::config().app.url.clone();
    let host = origin.split("//").last().unwrap_or("localhost");
    let host = host.split(['/', ':']).next().unwrap_or("localhost");

    format!("<verify.{mark}@{host}>")
}

/// Holds no link: it is signed when the email is sent, so none sits in the queue.
#[derive(Queueable)]
pub struct SendVerificationEmail {
    pub verification_id: u64,
    pub nonce: String,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl SendVerificationEmail {
    async fn handle(self) -> laravel::Result<()> {
        let Some(record) = EmailVerification::find(self.verification_id).await? else {
            return Ok(());
        };
        let Some(user) = User::find(record.user_id).await? else {
            return Ok(());
        };
        let now = laravel::now().timestamp();
        if record.nonce != self.nonce {
            return Ok(());
        }
        if user.email_verified_at.is_some() || record.email != user.email || user.is_frozen() {
            return settle(record.id, CANCELLED, None).await;
        }
        let Some(expires) = record.expires_at.filter(|_| !has_expired(&record)) else {
            return Ok(());
        };
        // Asked for twice, sent once.
        if record.delivered_at.is_some() && record.delivered_at >= record.sent_at {
            return Ok(());
        }
        match record.state.as_deref() {
            Some(SENDING) => {
                // Another worker holds it, or died holding it.
                if record.claimed_until.is_none_or(|until| until <= now) {
                    give_up_unknown(record.id).await?;
                }
                return Ok(());
            }
            Some(FAILED | UNKNOWN | CANCELLED) => return Ok(()),
            _ => {}
        }
        // Two workers that read the same count: only one of them moves it on.
        let claimed = update!(
            EmailVerification::query()
                .filter(EmailVerification::id.eq(record.id))
                .filter(EmailVerification::attempts.eq(record.attempts)) {
                attempts: record.attempts + 1,
                state: Some(SENDING.to_owned()),
                claimed_until: Some(laravel::now().plus(CLAIM_MINUTES.minutes()).timestamp()),
            }
        )
        .await?;
        if claimed == 0 {
            return Ok(());
        }

        let url =
            laravel::url::temporary_signed_route(verification::preview, expires, (user.id, record.nonce.clone()))?;
        let locale = record.locale.clone().unwrap_or_else(lang::locale);
        let sent = mail::to(&user)
            .locale(locale)
            .send(VerifyEmailAddress {
                url,
                minutes: LINK_MINUTES,
                message_id: message_id(&record),
            })
            .await;
        let provider_id = sent.as_ref().ok().and_then(|sent| sent.id().map(str::to_owned));
        if let Err(error) = sent {
            // A refusal is final; anything else may pass. Neither is stored in the server's words.
            if error.is::<Refused>() {
                tracing::warn!(verification_id = record.id, "the mail server refused a confirmation");
                return settle(record.id, FAILED, Some("refused")).await;
            }
            settle(record.id, RETRY, Some("unavailable")).await?;
            return Err(error);
        }
        // By query: the claim was written past this row, which would skip what looks unchanged.
        update!(EmailVerification::query().filter(EmailVerification::id.eq(record.id)) {
            state: Some(SENT.to_owned()),
            provider_id: provider_id,
            claimed_until: None::<Timestamp>,
            queued_at: None::<Timestamp>,
            delivered_at: laravel::now().timestamp(),
            failed_at: None::<Timestamp>,
            failure: None::<String>,
        })
        .await?;

        Ok(())
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        update!(
            EmailVerification::query()
                .filter(EmailVerification::id.eq(self.verification_id))
                .filter(EmailVerification::nonce.eq(self.nonce.clone())) {
                state: Some(FAILED.to_owned()),
                queued_at: None::<Timestamp>,
                claimed_until: None::<Timestamp>,
                failed_at: laravel::now().timestamp(),
                failure: Some("unavailable".to_owned()),
            }
        )
        .await?;

        Ok(())
    }
}
