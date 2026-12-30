//! The two mails of an invitation: the one the sender asked for, after seeing it, and one
//! reminder. A job carries only ids, never the code.

use laravel::db::{self, col};
use laravel::lang;
use laravel::mail::{self, Mailable, Message};
use laravel::model::update;
use laravel::queue::job;
use laravel::rate_limit::{self, Limit};
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Held, State, VALID_DAYS, config, held, link, mailbox_proof, of, opted_out, state};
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

/// The mail in the parts its words are made of, so that they are put together in the
/// invitation's language.
#[derive(Clone, Debug)]
pub struct InvitationMail {
    pub sender: String,
    pub greeting: Option<String>,
    pub url: String,
    pub reminder: bool,
}

impl InvitationMail {
    fn subject(&self) -> String {
        if self.reminder {
            lang::get!("mail.invitation_reminder_subject", name = self.sender.clone())
        } else {
            lang::get!("mail.invitation_subject", name = self.sender.clone())
        }
    }

    /// The link is the last thing but one, the way to refuse the last.
    fn body(&self) -> String {
        let mut body = lang::get!("mail.invitation_text", name = self.sender.clone());
        if let Some(greeting) = &self.greeting {
            body.push_str("\n\n");
            body.push_str(greeting);
        }
        body.push_str("\n\n");
        body.push_str(&lang::get!("mail.invitation_link", url = self.url.clone()));
        body.push_str("\n\n");
        body.push_str(&lang::get!("mail.invitation_refuse"));

        body
    }
}

impl Mailable for InvitationMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject(self.subject()).text(self.body()))
    }
}

/// The mail of one invitation. `proof` is what only the mailbox may hold: the preview shows
/// dots in its place.
fn words(row: &Invitation, sender: &User, proof: &str, reminder: bool) -> laravel::Result<InvitationMail> {
    Ok(InvitationMail {
        sender: sender.name.clone(),
        greeting: row.greeting.clone(),
        url: format!("{}?stop={proof}", link(row)?),
        reminder,
    })
}

/// What the sender looks at before sending, and the mark that they saw exactly this.
#[derive(Debug, Serialize)]
pub struct Preview {
    pub subject: String,
    pub body: String,
    pub digest: String,
}

pub fn preview(row: &Invitation, sender: &User) -> laravel::Result<Preview> {
    let mail = words(row, sender, "......", false)?;
    let ambient = lang::locale();
    lang::set_locale(row.locale.clone());
    let (subject, body) = (mail.subject(), mail.body());
    lang::set_locale(ambient);
    let digest = audience::hex(&Sha256::digest(format!("{subject}\n{body}").as_bytes()));

    Ok(Preview { subject, body, digest })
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
    if row.channel != "email" || !matches!(state(&row), State::Draft | State::Waiting) || !accounts::may_invite(sender)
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
        .send(words(
            &row,
            &sender,
            &mailbox_proof(row.id, row.code_version)?,
            reminder,
        )?)
        .await?;

    Ok(())
}

/// Everything that keeps a mail from leaving. None of it is told to the sender.
async fn may_reach(row: &Invitation, sender: &User, address: &str) -> laravel::Result<bool> {
    if is_demo(address) || is_demo(&sender.email) || row.declined_version > 0 || opted_out(address, sender.id).await? {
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
    // Half of the term is left, or less.
    let halfway = db::any(VALID_DAYS.map(|days| {
        col("invitations.valid_days").eq(days) & col("invitations.expires_at").le(now + (days * 12).hours())
    }));
    let due = Invitation::query()
        .filter(Invitation::channel.eq("email"))
        .filter(Invitation::sent_at.is_not_null() & Invitation::reminded_at.is_null())
        .filter(Invitation::revoked_at.is_null() & Invitation::uses.eq(0) & Invitation::expires_at.gt(now))
        .filter(halfway)
        .order_by(Invitation::id)
        .limit(500)
        .get()
        .await?;
    let mut reminded = 0;
    for row in due.iter() {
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
