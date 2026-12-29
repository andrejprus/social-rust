use laravel::lang;
use laravel::mail::{self, Mailable};
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use super::{EmailVerification, LINK_MINUTES, has_expired};
use crate::http::handlers::verification;
use crate::models::User;

#[derive(Mailable)]
#[mail(subject = Self::subject, view = "mail.verify-email")]
pub struct VerifyEmailAddress {
    pub url: String,
    pub minutes: i64,
}

impl VerifyEmailAddress {
    fn subject(&self) -> String {
        lang::get!("mail.verify_subject")
    }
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
        let Some(mut record) = EmailVerification::find(self.verification_id).await? else {
            return Ok(());
        };
        let Some(user) = User::find(record.user_id).await? else {
            return Ok(());
        };
        let (Some(expires), None) = (record.expires_at, user.email_verified_at) else {
            return Ok(());
        };
        if record.nonce != self.nonce || record.email != user.email || has_expired(&record) {
            return Ok(());
        }
        // Asked for twice, sent once.
        if record.delivered_at.is_some() && record.delivered_at >= record.sent_at {
            return Ok(());
        }

        let url =
            laravel::url::temporary_signed_route(verification::preview, expires, (user.id, record.nonce.clone()))?;
        mail::to(&user)
            .send(VerifyEmailAddress {
                url,
                minutes: LINK_MINUTES,
            })
            .await?;
        update!(record {
            queued_at: None::<Timestamp>,
            delivered_at: laravel::now().timestamp(),
            failed_at: None::<Timestamp>,
            failure: None::<String>
        })
        .await?;

        Ok(())
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        let reason: String = error.to_string().chars().take(250).collect();
        update!(
            EmailVerification::query()
                .filter(EmailVerification::id.eq(self.verification_id))
                .filter(EmailVerification::nonce.eq(self.nonce.clone())) {
                queued_at: None::<Timestamp>,
                failed_at: laravel::now().timestamp(),
                failure: reason,
            }
        )
        .await?;

        Ok(())
    }
}
