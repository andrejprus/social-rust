//! What an owner is told about changes to the safety of their account. No secret is ever part of
//! it: no password, code or link that signs in.

use laravel::mail::{self, Mailable, Message};
use laravel::model::create;
use laravel::time::Timestamp;
use laravel::{db, lang};
use serde::{Deserialize, Serialize};

use crate::domain::credentials::SendBackupNotice;
use crate::domain::notifications::{self, About, Kind};
use crate::models::{AccountContact, BACKUP_EMAIL, SecurityNotice, User};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecurityEvent {
    PasswordChanged,
    /// Through a reset link, which has a mail of its own.
    PasswordReset,
    TwoFactorEnabled,
    TwoFactorDisabled,
    RecoveryCodesRegenerated,
    RecoveryCodeUsed,
    /// The login address was changed; the new one is told.
    EmailReplaced,
    /// The change was taken back from the address it left.
    EmailDisputed,
    BackupAdded,
    BackupRemoved,
}

impl SecurityEvent {
    /// How the notice is stored.
    pub fn kind(self) -> &'static str {
        match self {
            Self::PasswordChanged => "password_changed",
            Self::PasswordReset => "password_reset",
            Self::TwoFactorEnabled => "two_factor_enabled",
            Self::TwoFactorDisabled => "two_factor_disabled",
            Self::RecoveryCodesRegenerated => "recovery_codes_regenerated",
            Self::RecoveryCodeUsed => "recovery_code_used",
            Self::EmailReplaced => "email_replaced",
            Self::EmailDisputed => "email_disputed",
            Self::BackupAdded => "backup_added",
            Self::BackupRemoved => "backup_removed",
        }
    }

    /// The subject and the opening sentence of its mail.
    fn words(self, time: &str) -> (String, String) {
        match self {
            Self::PasswordChanged | Self::PasswordReset => (
                lang::get!("mail.security.password_changed_subject"),
                lang::get!("mail.security.password_changed_text", time = time),
            ),
            Self::EmailReplaced => (
                lang::get!("mail.security.email_replaced_subject"),
                lang::get!("mail.security.email_replaced_text", time = time),
            ),
            Self::EmailDisputed => (
                lang::get!("mail.security.email_disputed_subject"),
                lang::get!("mail.security.email_disputed_text", time = time),
            ),
            Self::BackupAdded => (
                lang::get!("mail.security.backup_added_subject"),
                lang::get!("mail.security.backup_added_text", time = time),
            ),
            Self::BackupRemoved => (
                lang::get!("mail.security.backup_removed_subject"),
                lang::get!("mail.security.backup_removed_text", time = time),
            ),
            Self::TwoFactorEnabled => (
                lang::get!("mail.security.two_factor_enabled_subject"),
                lang::get!("mail.security.two_factor_enabled_text", time = time),
            ),
            Self::TwoFactorDisabled => (
                lang::get!("mail.security.two_factor_disabled_subject"),
                lang::get!("mail.security.two_factor_disabled_text", time = time),
            ),
            Self::RecoveryCodesRegenerated => (
                lang::get!("mail.security.recovery_codes_regenerated_subject"),
                lang::get!("mail.security.recovery_codes_regenerated_text", time = time),
            ),
            Self::RecoveryCodeUsed => (
                lang::get!("mail.security.recovery_code_used_subject"),
                lang::get!("mail.security.recovery_code_used_text", time = time),
            ),
        }
    }
}

pub struct SecurityMail {
    pub event: SecurityEvent,
    pub at: Timestamp,
    /// Where to set a new password.
    pub url: String,
}

impl Mailable for SecurityMail {
    fn build(&self) -> laravel::Result<Message> {
        let time = self.at.strftime("%Y-%m-%d %H:%M UTC").to_string();
        let (subject, what) = self.event.words(&time);
        let advice = lang::get!("mail.security.advice", url = self.url.clone());

        Ok(Message::new().subject(subject).text(format!("{what}\n\n{advice}")))
    }
}

/// How many of the latest notices the settings show.
const SHOWN: u64 = 20;

/// A notice as its owner reads it.
#[derive(Serialize)]
pub struct Notice {
    pub id: u64,
    pub kind: String,
    /// The browser it came from, where one was noted.
    pub device: Option<String>,
    pub at: Timestamp,
}

pub async fn recent(user_id: u64) -> laravel::Result<Vec<Notice>> {
    let notices = SecurityNotice::query()
        .filter(SecurityNotice::user_id.eq(user_id))
        .latest(SecurityNotice::id)
        .limit(SHOWN)
        .get()
        .await?;

    Ok(notices
        .into_iter()
        .map(|notice| Notice {
            id: notice.id,
            kind: notice.kind,
            device: notice.user_agent,
            at: notice.created_at,
        })
        .collect())
}

/// Keeps a notice of it for the owner.
pub async fn note(user: &User, event: SecurityEvent) -> laravel::Result<()> {
    let notice = create!(SecurityNotice {
        user_id: user.id,
        kind: event.kind(),
        user_agent: None::<String>,
    })
    .await?;
    let kind = match event {
        SecurityEvent::PasswordChanged => Kind::PasswordChanged,
        SecurityEvent::PasswordReset => Kind::PasswordReset,
        SecurityEvent::TwoFactorEnabled => Kind::TwoFactorEnabled,
        SecurityEvent::TwoFactorDisabled => Kind::TwoFactorDisabled,
        SecurityEvent::RecoveryCodesRegenerated => Kind::RecoveryCodesRegenerated,
        SecurityEvent::RecoveryCodeUsed => Kind::RecoveryCodeUsed,
        SecurityEvent::EmailReplaced | SecurityEvent::EmailDisputed => Kind::EmailChanged,
        SecurityEvent::BackupAdded => Kind::BackupAdded,
        SecurityEvent::BackupRemoved => Kind::BackupRemoved,
    };
    let key = format!("notice:{}", notice.id);
    notifications::security(user.id, kind, key, About::Notice(notice.id)).await?;

    Ok(())
}

/// Keeps a notice and mails the owner, through the queue.
pub async fn tell(user: &User, event: SecurityEvent) -> laravel::Result<()> {
    db::transaction(async |_| {
        note(user, event).await?;
        let at = laravel::now().timestamp();
        mail::to(user)
            .queue(SecurityMail {
                event,
                at,
                url: format!("{}/forgot-password", laravel::config().app.url),
            })
            .await?;
        // Each backup address hears it too, one job apiece, so that one that bounces is noticed.
        let backups = AccountContact::query()
            .filter(AccountContact::user_id.eq(user.id))
            .filter(AccountContact::kind.eq(BACKUP_EMAIL))
            .filter(AccountContact::verified_at.is_not_null())
            .get()
            .await?;
        for backup in backups {
            SendBackupNotice {
                contact_id: backup.id,
                event,
                at,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    })
    .await
}
