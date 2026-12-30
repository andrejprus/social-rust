//! The mails of a change. A job carries the row and the version of its code, never the code.

use laravel::lang;
use laravel::mail::{self, Mailable, Message};
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use super::{code_of, is_open, is_taken, minutes_a_code_lasts, side};
use crate::http::handlers::change_disputes;
use crate::models::{AccountChange, ChangeStage};

pub struct EmailChangeCodeMail {
    pub code: String,
    /// Whether it goes to the address being left.
    pub leaving: bool,
    pub minutes: i64,
}

impl Mailable for EmailChangeCodeMail {
    fn build(&self) -> laravel::Result<Message> {
        let (subject, text) = if self.leaving {
            (
                lang::get!("mail.change_old_subject"),
                lang::get!("mail.change_old_text", code = self.code.clone(), minutes = self.minutes),
            )
        } else {
            (
                lang::get!("mail.change_new_subject"),
                lang::get!("mail.change_new_text", code = self.code.clone(), minutes = self.minutes),
            )
        };

        Ok(Message::new().subject(subject).text(text))
    }
}

/// Tells the address that was left, and gives it a way to take the change back.
pub struct EmailReplacedMail {
    pub at: Timestamp,
    pub url: String,
}

impl Mailable for EmailReplacedMail {
    fn build(&self) -> laravel::Result<Message> {
        let time = self.at.strftime("%Y-%m-%d %H:%M UTC").to_string();
        Ok(Message::new()
            .subject(lang::get!("mail.email_replaced_subject"))
            .text(lang::get!(
                "mail.email_replaced_text",
                time = time,
                url = self.url.clone()
            )))
    }
}

#[derive(Queueable)]
pub struct SendChangeCode {
    pub change_id: u64,
    pub version: i64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl SendChangeCode {
    async fn handle(self) -> laravel::Result<()> {
        let Some(change) = AccountChange::find(self.change_id).await? else {
            return Ok(());
        };
        let Some(side) = side(&change).filter(|_| is_open(&change)) else {
            return Ok(());
        };
        if change.code_version != self.version || change.sent_version == Some(self.version) {
            return Ok(());
        }
        let leaving = side == "old";
        let to = if leaving { &change.old_value } else { &change.new_value };
        // Nothing goes to a mailbox that belongs to another account, and the screen says nothing.
        if !leaving && is_taken(to, change.user_id).await? {
            return Ok(());
        }

        mail::to(to.as_str())
            .send(EmailChangeCodeMail {
                code: code_of(&change, side)?,
                leaving,
                minutes: minutes_a_code_lasts(),
            })
            .await?;
        update!(
            AccountChange::query().filter(AccountChange::id.eq(change.id)) {
                sent_version: Some(self.version),
            }
        )
        .await?;

        Ok(())
    }
}

/// Holds no link: it is signed when the mail is sent, so none sits in the queue.
#[derive(Queueable)]
pub struct SendReplacedNotice {
    pub change_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl SendReplacedNotice {
    async fn handle(self) -> laravel::Result<()> {
        let Some(change) = AccountChange::find(self.change_id).await? else {
            return Ok(());
        };
        let (Some(at), Some(until)) = (change.completed_at, change.revert_until) else {
            return Ok(());
        };
        if change.stage != ChangeStage::Completed.as_str() {
            return Ok(());
        }
        let url = laravel::url::temporary_signed_route(change_disputes::show, until, change.public_id.clone())?;
        mail::to(change.old_value.as_str())
            .send(EmailReplacedMail { at, url })
            .await?;

        Ok(())
    }
}
