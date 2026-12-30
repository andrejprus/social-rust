//! Backup addresses and a phone number: how else an owner can be reached.

use laravel::db;
use laravel::model::{create, update};
use laravel::time::ToSpan;
use serde::Serialize;

use super::delivery::SendContactCode;
use super::{ChangeStage, codes, minutes_a_code_lasts, now};
use crate::domain::security::{self, SecurityEvent};
use crate::models::{AccountChange, AccountContact, BACKUP_EMAIL, PHONE, User};

/// A contact as its owner reads it. A number shows its last digits only.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub id: u64,
    pub kind: String,
    pub value: String,
    pub verified: bool,
    pub bounced: bool,
}

pub fn masked_phone(number: &str) -> String {
    let shown = number.len().saturating_sub(3);

    format!("+{}{}", "\u{2022}".repeat(shown.saturating_sub(1)), &number[shown..])
}

/// `+`, a country code that does not start with zero, and 7 to 15 digits in all: E.164.
pub fn is_phone(number: &str) -> bool {
    number.strip_prefix('+').is_some_and(|digits| {
        (7..=15).contains(&digits.len()) && !digits.starts_with('0') && digits.bytes().all(|byte| byte.is_ascii_digit())
    })
}

pub async fn of(user: u64) -> laravel::Result<Vec<Contact>> {
    Ok(AccountContact::query()
        .filter(AccountContact::user_id.eq(user))
        .oldest(AccountContact::id)
        .get()
        .await?
        .into_iter()
        .map(|row| Contact {
            value: if row.kind == PHONE {
                masked_phone(&row.value)
            } else {
                row.value
            },
            id: row.id,
            kind: row.kind,
            verified: row.verified_at.is_some(),
            bounced: row.bounced_at.is_some(),
        })
        .collect())
}

/// Somebody else's contact and one that does not exist look the same.
pub async fn find(user: u64, id: u64) -> laravel::Result<Option<AccountContact>> {
    AccountContact::query()
        .filter(AccountContact::user_id.eq(user))
        .filter(AccountContact::id.eq(id))
        .first()
        .await
}

pub fn code_of_contact(contact: &AccountContact) -> laravel::Result<String> {
    codes::of(&format!("contact:{}:{}", contact.id, contact.code_version))
}

async fn send_code(contact: &AccountContact) -> laravel::Result<()> {
    SendContactCode {
        contact_id: contact.id,
        version: contact.code_version,
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Adds a backup address and mails its code, or a number, which nothing can prove and nothing
/// uses. Adding what is there already changes nothing.
pub async fn add(user: &User, kind: &str, value: &str) -> laravel::Result<()> {
    let held = AccountContact::query()
        .filter(AccountContact::user_id.eq(user.id))
        .filter(AccountContact::kind.eq(kind))
        .filter(AccountContact::value.eq(value))
        .exists()
        .await?;
    if held {
        return Ok(());
    }
    let mail = kind == BACKUP_EMAIL;
    let contact = create!(AccountContact {
        user_id: user.id,
        kind: kind,
        value: value,
        code_version: 1_i64,
        code_sent_at: mail.then(now),
    })
    .await?;
    if mail {
        send_code(&contact).await?;
    }

    Ok(())
}

/// Mails a new code, which ends the one before it. A verified address needs none.
pub async fn resend_code(contact: &AccountContact) -> laravel::Result<()> {
    if contact.kind != BACKUP_EMAIL || contact.verified_at.is_some() {
        return Ok(());
    }
    let mut contact = contact.clone();
    let version = contact.code_version + 1;
    update!(contact {
        code_version: version,
        code_sent_at: Some(now()),
    })
    .await?;

    send_code(&contact).await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    Verified,
    Wrong,
    Stale,
}

pub async fn verify(user: &User, contact: &AccountContact, code: &str) -> laravel::Result<Proof> {
    if contact.verified_at.is_some() {
        return Ok(Proof::Verified);
    }
    let fresh = contact
        .code_sent_at
        .is_some_and(|sent| sent + minutes_a_code_lasts().minutes() > now());
    if contact.kind != BACKUP_EMAIL || !fresh {
        return Ok(Proof::Stale);
    }
    if !codes::matches(code, &code_of_contact(contact)?) {
        return Ok(Proof::Wrong);
    }
    db::transaction(async |_| {
        let changed = update!(
            AccountContact::query()
                .filter(AccountContact::id.eq(contact.id))
                .filter(AccountContact::code_version.eq(contact.code_version))
                .filter(AccountContact::verified_at.is_null()) {
                verified_at: Some(now()),
                bounced_at: None,
            }
        )
        .await?;
        if changed == 1 {
            security::tell(user, SecurityEvent::BackupAdded).await?;
        }

        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(Proof::Verified)
}

/// Removes a contact. A backup address that was in use tells the owner, and a swap waiting to
/// use it is given up.
pub async fn remove(user: &User, contact: AccountContact) -> laravel::Result<()> {
    db::transaction(async |_| {
        let in_use = contact.kind == BACKUP_EMAIL && contact.verified_at.is_some();
        if contact.kind == BACKUP_EMAIL {
            update!(
                AccountChange::query()
                    .filter(AccountChange::user_id.eq(user.id))
                    .filter(AccountChange::kind.eq("email_swap"))
                    .filter(AccountChange::new_value.eq(contact.value.clone()))
                    .filter(AccountChange::stage.is_in(ChangeStage::OPEN)) {
                    stage: ChangeStage::Cancelled.as_str(),
                    cancelled_at: Some(now()),
                }
            )
            .await?;
        }
        contact.clone().delete().await?;
        if in_use {
            security::tell(user, SecurityEvent::BackupRemoved).await?;
        }

        Ok(())
    })
    .await
}

/// Starts making a verified backup address the login, agreed to from the present one.
pub async fn swap(user: &User, contact: &AccountContact) -> laravel::Result<bool> {
    let usable = contact.kind == BACKUP_EMAIL && contact.verified_at.is_some() && user.email_verified_at.is_some();
    if !usable || contact.value == user.email {
        return Ok(false);
    }
    super::open(user, "email_swap", ChangeStage::AwaitOld, &contact.value).await?;

    Ok(true)
}
