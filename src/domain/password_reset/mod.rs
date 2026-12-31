//! Password reset links and the contact path for people without their mailbox. The framework's
//! `Passwords` makes, hashes and checks the token; the row here gives each link a shorter life,
//! a state, and the claim that lets it be used only once.

use laravel::auth::Passwords;
use laravel::auth::events::PasswordReset as PasswordResetEvent;
use laravel::mail::{self, Mailable, Message};
use laravel::model::{create, update};
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;
use laravel::view::{data, view};
use laravel::{db, lang, str};

use crate::config::accounts::AccountsConfig;
use crate::domain::passwords::{Secret, hashing};
use crate::domain::registration::newsletter;
use crate::domain::security::{self, SecurityEvent};
use crate::domain::sessions::{self, Reason};
use crate::domain::{credentials, passwords};
use crate::models::{PasswordReset, RecoveryRequest, User};

pub const LINK_MINUTES: i64 = 30;

/// Reset requests one address may make per hour, whether or not it has an account.
pub const REQUESTS_PER_HOUR: u32 = 5;

/// Contact requests accepted per contact address per day.
pub const RECOVERY_PER_DAY: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetState {
    New,
    Sent,
    Used,
    Expired,
}

impl PasswordReset {
    pub fn state(&self, now: Timestamp) -> ResetState {
        if self.used_at.is_some() {
            ResetState::Used
        } else if self.cancelled_at.is_some() || self.expires_at <= now {
            ResetState::Expired
        } else if self.sent_at.is_some() {
            ResetState::Sent
        } else {
            ResetState::New
        }
    }

    pub fn is_open(&self) -> bool {
        matches!(
            self.state(Timestamp::from(laravel::now())),
            ResetState::New | ResetState::Sent
        )
    }
}

pub async fn find_link(public_id: &str) -> laravel::Result<Option<PasswordReset>> {
    PasswordReset::first_where(PasswordReset::public_id.eq(public_id.to_owned())).await
}

/// The link a new reset opens. The token travels in the fragment, which browsers never send, so it
/// reaches no request log, proxy log or `Referer`. The origin is the configured one, never the
/// request's `Host`.
fn link(public_id: &str, token: &str, email: &str) -> String {
    let origin = laravel::config().app.url.clone();

    format!(
        "{origin}/reset-password/{public_id}#token={token}&email={}",
        encode(email)
    )
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub struct ResetLinkMail {
    pub url: String,
}

impl Mailable for ResetLinkMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new().subject(lang::get!("Reset your password")).view(view(
            "laravel::auth.reset-password",
            data! { url => self.url, minutes => LINK_MINUTES },
        )))
    }
}

/// Kills the links that were not used yet: whatever changes how an account is entered calls this.
pub async fn cancel_open(user: u64) -> laravel::Result<()> {
    update!(
        PasswordReset::query().filter(
            PasswordReset::user_id.eq(user)
                & PasswordReset::used_at.is_null()
                & PasswordReset::cancelled_at.is_null()
        ) {
            cancelled_at: Some(Timestamp::from(laravel::now())),
        }
    )
    .await?;

    Ok(())
}

/// Mails a link if the address has an account. The outcome looks the same either way.
pub async fn request_link(passwords: &Passwords<User>, email: &str) -> laravel::Result<()> {
    if let Err(limit) =
        rate_limit::attempt(&format!("password-reset:{email}"), Limit::per_hour(REQUESTS_PER_HOUR)).await?
    {
        let minutes = limit.retry_after().as_secs().div_ceil(60).max(1);
        invalid!(email => lang::get!("password.too_many_requests", minutes = minutes));
    }

    mail_link(passwords, email).await
}

/// The link of a dispute, which the public allowance of the address must not hold back.
pub async fn send_now(passwords: &Passwords<User>, user: &User) -> laravel::Result<()> {
    // The framework sends nothing within a minute of the last token, which may be the other
    // party's doing. The key is the framework's own; a test fails if it changes.
    laravel::cache::forget(&format!("password_reset:web:{}", user.id)).await?;

    mail_link(passwords, &user.email).await
}

async fn mail_link(passwords: &Passwords<User>, email: &str) -> laravel::Result<()> {
    passwords
        .send_reset_link_with(email, async |user: User, token| {
            let now = Timestamp::from(laravel::now());
            let public_id = str::random(32);
            // A new link replaces every earlier one.
            cancel_open(user.id).await?;
            let reset = create!(PasswordReset {
                public_id: public_id.clone(),
                user_id: user.id,
                expires_at: now + LINK_MINUTES.minutes(),
            })
            .await?;

            mail::to(&user).queue(ResetLinkMail { url: link(&public_id, &token, email) }).await?;
            update!(PasswordReset::query().filter(PasswordReset::id.eq(reset.id)) { sent_at: Some(Timestamp::from(laravel::now())) }).await?;

            Ok(())
        })
        .await
}

pub struct ResetDoneMail {
    pub login_url: String,
}

impl Mailable for ResetDoneMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(lang::get!("mail.password_reset_done_subject"))
            .text(lang::get!(
                "mail.password_reset_done_text",
                url = self.login_url.clone()
            )))
    }
}

/// The answer for a link that cannot be used, whatever the reason.
fn invalid_link() -> laravel::Error {
    laravel::validation::InvalidInput::new()
        .with("email", lang::get!("This password reset token is invalid."))
        .into()
}

/// Sets the new password with a link. Claiming the link, storing the hash and ending old access
/// commit together or not at all, so of two concurrent submissions one wins.
///
/// `Passwords::reset` would hash inside that transaction, which holds the only write lock, so the
/// hash is made first and stored here. The token left in the cache opens nothing: every use needs
/// an open row, and the next request replaces it.
pub async fn complete(
    passwords: &Passwords<User>,
    public_id: &str,
    email: &str,
    token: &str,
    password: &Secret,
) -> laravel::Result<User> {
    let Some(reset) = find_link(public_id).await?.filter(PasswordReset::is_open) else {
        return Err(invalid_link());
    };
    let Some(user) = passwords
        .validate(email, token)
        .await?
        .filter(|user| user.id == reset.user_id)
    else {
        return Err(invalid_link());
    };
    // Only for someone who holds a valid token, so this answers no guesses.
    if hashing::verify(password, Some(&user.password)).await? {
        invalid!(password => lang::get!("password.same_as_current"));
    }
    if passwords::matches_account(password.as_str(), &user).await? {
        invalid!(password => lang::get!("password.same_as_login"));
    }

    let hash = hashing::make(password).await?;

    let user = db::transaction(async |_| {
        let now = Timestamp::from(laravel::now());
        let claimed = update!(
            PasswordReset::query().filter(
                PasswordReset::id.eq(reset.id)
                    & PasswordReset::used_at.is_null()
                    & PasswordReset::cancelled_at.is_null()
                    & PasswordReset::expires_at.gt(now)
            ) {
                used_at: Some(now),
            }
        )
        .await?;
        if claimed != 1 {
            return Err(invalid_link());
        }

        // The new hash ends every session and remembered browser of the account.
        let stored = update!(
            User::query().filter(User::id.eq(user.id) & User::email.eq(user.email.clone())) {
                password: hash.clone(),
                remember_token: None,
                password_changed_at: Some(now),
            }
        )
        .await?;
        if stored != 1 {
            return Err(invalid_link());
        }
        let mut user = User::find_or_fail(user.id).await?;
        // What was set up on an address nobody had shown to be theirs may be someone else's
        // doing; the link proves whose the mailbox is. A second step would lock the owner out,
        // and news asked for would be taken for the owner's consent at confirmation.
        if user.email_verified_at.is_none() {
            newsletter::cancel(user.id).await?;
            if user.two_factor.is_some() {
                update!(User::query().filter(User::id.eq(user.id)) { two_factor: None }).await?;
                user.two_factor = None;
            }
        }
        // The handle may have changed while the hash was made; refusing here leaves the link usable.
        if passwords::matches_account(password.as_str(), &user).await? {
            invalid!(password => lang::get!("password.same_as_login"));
        }

        sessions::end_others(user.id, None, Reason::PasswordReset).await?;
        // Whoever could ask for one may be the reason for the reset.
        credentials::cancel_open(user.id).await?;
        // The mail below says it; this keeps it with the other things the owner was told.
        security::note(&user, SecurityEvent::PasswordReset).await?;
        let login_url = format!("{}/login", laravel::config().app.url);
        mail::to(&user).queue(ResetDoneMail { login_url }).await?;

        Ok(user)
    })
    .await?;
    laravel::event::dispatch(PasswordResetEvent { user: user.clone() }).await?;

    Ok(user)
}

/// Tells the operator that a request waits. It carries the number only: nothing that was typed,
/// and nothing about whether an account exists.
pub struct RecoveryAlertMail {
    pub id: u64,
}

impl Mailable for RecoveryAlertMail {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(lang::get!("mail.recovery_alert_subject"))
            .text(lang::get!("mail.recovery_alert_text", id = self.id)))
    }
}

async fn alert_operator(id: u64) -> laravel::Result<()> {
    if let Some(operator) = &laravel::config().section::<AccountsConfig>().recovery_alert_email {
        mail::to(operator.as_str()).queue(RecoveryAlertMail { id }).await?;
    }

    Ok(())
}

/// Marks a request as dealt with. Returns whether an open one had that number.
pub async fn handle_recovery(id: u64) -> laravel::Result<bool> {
    let changed = update!(
        RecoveryRequest::query()
            .filter(RecoveryRequest::id.eq(id))
            .filter(RecoveryRequest::handled_at.is_null()) {
            handled_at: Some(Timestamp::from(laravel::now())),
        }
    )
    .await?;

    Ok(changed == 1)
}

/// Keeps a contact request for a person to read. It never touches an account, and the answer does
/// not depend on whether one exists.
pub async fn request_recovery(account_email: &str, contact_email: &str, details: &str) -> laravel::Result<()> {
    let key = format!("account-recovery:{contact_email}");
    if rate_limit::attempt(&key, Limit::per_day(RECOVERY_PER_DAY))
        .await?
        .is_err()
    {
        invalid!(contact_email => lang::get!("recovery.too_many"));
    }

    let repeated = RecoveryRequest::query()
        .filter(
            RecoveryRequest::account_email.eq(account_email.to_owned())
                & RecoveryRequest::contact_email.eq(contact_email.to_owned())
                & RecoveryRequest::details.eq(details.to_owned())
                // Asked again after it was dealt with, it is a new request.
                & RecoveryRequest::handled_at.is_null(),
        )
        .exists()
        .await?;
    if !repeated {
        let request = create!(RecoveryRequest {
            account_email: account_email,
            contact_email: contact_email,
            details: details,
        })
        .await?;
        alert_operator(request.id).await?;
    }

    Ok(())
}
