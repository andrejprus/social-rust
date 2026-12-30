//! The two mails of an invitation: the one the sender asked for, after seeing it, and one
//! reminder. A job carries only ids, never the code.

use laravel::mail::{self, Mailable, Message};
use laravel::model::update;
use laravel::queue::job;
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use laravel::{db, lang};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Held, State, config, held, link, of, opted_out, state};
use crate::domain::posts::audience;
use crate::domain::{accounts, blocking, follows};
use crate::models::{Invitation, User};

/// The demo accounts are never written to and never write.
fn is_demo(address: &str) -> bool {
    address
        .strip_prefix("user")
        .and_then(|rest| rest.strip_suffix("@example.com"))
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=10).contains(&number))
}

#[derive(Clone, Debug)]
pub struct InvitationMail {
    pub subject: String,
    pub body: String,
}

impl Mailable for InvitationMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject(self.subject.clone()).text(self.body.clone()))
    }
}

/// The words of the mail, as previewed and as sent. The link is the last thing in it.
pub fn words(row: &Invitation, sender: &User, url: &str, reminder: bool) -> InvitationMail {
    let subject = if reminder {
        lang::get!("mail.invitation_reminder_subject", name = sender.name.clone())
    } else {
        lang::get!("mail.invitation_subject", name = sender.name.clone())
    };
    let mut body = lang::get!("mail.invitation_text", name = sender.name.clone());
    if let Some(greeting) = &row.greeting {
        body.push_str("\n\n");
        body.push_str(greeting);
    }
    body.push_str("\n\n");
    body.push_str(&lang::get!("mail.invitation_link", url = url));
    body.push_str("\n\n");
    body.push_str(&lang::get!("mail.invitation_refuse"));

    InvitationMail { subject, body }
}

/// What the sender looks at before sending, and the mark that they saw exactly this.
#[derive(Debug, Serialize)]
pub struct Preview {
    pub subject: String,
    pub body: String,
    pub digest: String,
}

pub fn preview(row: &Invitation, sender: &User) -> laravel::Result<Preview> {
    let mail = words(row, sender, &link(row)?, false);
    let digest = audience::hex(&Sha256::digest(format!("{}\n{}", mail.subject, mail.body).as_bytes()));

    Ok(Preview {
        subject: mail.subject,
        body: mail.body,
        digest,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Requested {
    Queued,
    /// What would be sent is no longer what was looked at.
    PreviewStale,
    Off,
    /// The sender's mails of today are used up.
    Limit,
    NotSendable,
}

/// Asks for the mail. It answers the same whatever becomes of the address.
pub async fn request(sender: &User, id: u64, digest: &str) -> laravel::Result<Requested> {
    if !config().mail {
        return Ok(Requested::Off);
    }
    let Some(row) = of(sender.id, id).await? else {
        return Ok(Requested::NotSendable);
    };
    if row.channel != "email"
        || !matches!(state(&row), State::Draft | State::Waiting)
        || !accounts::may_invite(sender)
    {
        return Ok(Requested::NotSendable);
    }
    if preview(&row, sender)?.digest != digest {
        return Ok(Requested::PreviewStale);
    }
    let daily = Limit::per_day(config().daily_mail);
    if rate_limit::attempt(&format!("invitation-mail:{}", sender.id), daily)
        .await?
        .is_err()
    {
        return Ok(Requested::Limit);
    }
    let seq = db::transaction(async |_| {
        Invitation::query()
            .filter(Invitation::id.eq(id))
            .increment(Invitation::send_seq, 1)
            .await?;

        Ok(Invitation::find_or_fail(id).await?.send_seq)
    })
    .await?;
    SendInvitation {
        invitation: id,
        seq,
        reminder: false,
    }
    .dispatch()
    .await?;

    Ok(Requested::Queued)
}

#[derive(Debug, Clone, Serialize, Deserialize, laravel::queue::Queueable)]
pub struct SendInvitation {
    pub invitation: u64,
    pub seq: i64,
    pub reminder: bool,
}

/// One attempt: a mail that may already have left is not sent again.
#[job(tries = 1)]
impl SendInvitation {
    async fn handle(self) -> laravel::Result<()> {
        deliver(self.invitation, self.seq, self.reminder).await
    }
}

pub async fn deliver(id: u64, seq: i64, reminder: bool) -> laravel::Result<()> {
    if !config().mail {
        return Ok(());
    }
    let Some(row) = Invitation::find(id).await? else {
        return Ok(());
    };
    let Held::Usable(row) = held(id, row.code_version).await? else {
        return Ok(());
    };
    let Some(address) = row.recipient_email.clone() else {
        return Ok(());
    };
    // Claimed before anything leaves, so a repeated job sends nothing.
    if !reminder {
        let claimed = update!(
            Invitation::query()
                .filter(Invitation::id.eq(id))
                .filter(Invitation::sent_seq.lt(seq)) {
                sent_seq: seq,
                sent_at: Some(laravel::now().timestamp()),
            }
        )
        .await?;
        if claimed != 1 {
            return Ok(());
        }
    }
    let Some(sender) = User::find(row.sender_id).await? else {
        return Ok(());
    };
    if !may_reach(&row, &sender, &address).await? {
        return Ok(());
    }
    mail::to(address.as_str())
        .locale(row.locale.clone())
        .send(words(&row, &sender, &link(&row)?, reminder))
        .await?;

    Ok(())
}

/// Everything that keeps a mail from leaving. None of it is told to the sender.
async fn may_reach(row: &Invitation, sender: &User, address: &str) -> laravel::Result<bool> {
    if is_demo(address) || is_demo(&sender.email) || row.declined_version > 0 || opted_out(address).await? {
        return Ok(false);
    }
    if let Some(account) = User::first_where(User::email.eq(address)).await? {
        // S22: whoever turned invitations off gets none, and a block holds them back.
        if blocking::between(sender.id, account.id).await? || !follows::may_invite(account.id).await? {
            return Ok(false);
        }
    }
    let key = format!("invitation-to:{}", address.to_lowercase());
    let daily = Limit::per_day(config().daily_per_address);

    Ok(rate_limit::attempt(&key, daily).await?.is_ok())
}

/// Sends the one reminder of every mailed invitation that was not used, once half of its term
/// has passed. Claimed in the row first, so that no retry and no second run repeats it.
pub async fn remind() -> laravel::Result<u64> {
    if !config().mail {
        return Ok(0);
    }
    let now = laravel::now().timestamp();
    let due = Invitation::query()
        .filter(Invitation::channel.eq("email"))
        .filter(Invitation::sent_at.is_not_null() & Invitation::reminded_at.is_null())
        .filter(Invitation::revoked_at.is_null() & Invitation::uses.eq(0) & Invitation::expires_at.gt(now))
        .order_by(Invitation::id)
        .limit(500)
        .get()
        .await?;
    let mut reminded = 0;
    for row in due.iter() {
        let half: Timestamp = row.expires_at - (row.valid_days * 12).hours();
        if now < half {
            continue;
        }
        let claimed = update!(
            Invitation::query()
                .filter(Invitation::id.eq(row.id))
                .filter(Invitation::reminded_at.is_null()) {
                reminded_at: Some(now),
            }
        )
        .await?;
        if claimed != 1 {
            continue;
        }
        SendInvitation {
            invitation: row.id,
            seq: row.send_seq,
            reminder: true,
        }
        .dispatch()
        .await?;
        reminded += 1;
    }

    Ok(reminded)
}
