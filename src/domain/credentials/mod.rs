//! Changing what an account is entered with. A new address is proved from the present mailbox and
//! then from the new one; until both agree the old address stays the login.

mod codes;
mod contacts;
mod delivery;
mod disputes;
mod history;

use laravel::auth::events::EmailVerified;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use laravel::{db, str};

use crate::config::security::SecurityConfig;
use crate::domain::email_verification;
use crate::domain::notifications::push;
use crate::domain::password_reset;
use crate::domain::security::{self, SecurityEvent};
use crate::domain::sessions::{self, Reason};
use crate::models::{AccountChange, AccountContact, BACKUP_EMAIL, ChangeStage, LoginDevice, User};

pub use contacts::{
    Contact, Proof, add as add_contact, code_of_contact, find as find_contact, is_phone, masked_phone,
    of as contacts_of, remove as remove_contact, resend_code, swap, verify as verify_contact,
};
pub use delivery::{
    ContactCodeMail, EmailChangeCodeMail, EmailReplacedMail, SendBackupNotice, SendChangeCode, SendContactCode,
    SendReplacedNotice,
};
pub use disputes::{disputable, dispute, frozen_until, is_reserved};
pub use history::{Entry, Filters, History, history, history_count};

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn minutes_a_code_lasts() -> i64 {
    laravel::config().section::<SecurityConfig>().code_minutes.max(1)
}

/// Which mailbox the present code was sent to, while one is waited for.
fn side(change: &AccountChange) -> Option<&'static str> {
    match change.stage.as_str() {
        "await_old" => Some("old"),
        "await_new" => Some("new"),
        _ => None,
    }
}

pub fn code_of(change: &AccountChange, side: &str) -> laravel::Result<String> {
    codes::of(&format!(
        "account-change:{}:{side}:{}",
        change.public_id, change.code_version
    ))
}

async fn is_taken(address: &str, except: u64) -> laravel::Result<bool> {
    let held = User::query()
        .filter(User::email.eq(address) & User::id.ne(except))
        .exists()
        .await?;

    Ok(held || is_reserved(address, Some(except)).await?)
}

pub fn is_open(change: &AccountChange) -> bool {
    side(change).is_some() && change.expires_at > now()
}

/// The change an account is in the middle of.
pub async fn pending(user: u64) -> laravel::Result<Option<AccountChange>> {
    AccountChange::query()
        .filter(AccountChange::user_id.eq(user))
        .filter(AccountChange::stage.is_in(ChangeStage::OPEN))
        .filter(AccountChange::expires_at.gt(now()))
        .latest(AccountChange::id)
        .first()
        .await
}

/// Somebody else's change and one that does not exist look the same.
pub async fn find(user: u64, public_id: &str) -> laravel::Result<Option<AccountChange>> {
    AccountChange::query()
        .filter(AccountChange::user_id.eq(user))
        .filter(AccountChange::public_id.eq(public_id))
        .first()
        .await
}

pub async fn cancel_open(user: u64) -> laravel::Result<()> {
    update!(
        AccountChange::query()
            .filter(AccountChange::user_id.eq(user))
            .filter(AccountChange::stage.is_in(ChangeStage::OPEN)) {
            stage: ChangeStage::Cancelled.as_str(),
            cancelled_at: Some(now()),
        }
    )
    .await?;

    Ok(())
}

async fn send_code(change: &AccountChange) -> laravel::Result<()> {
    SendChangeCode {
        change_id: change.id,
        version: change.code_version,
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Starts a change to `email`, giving up any earlier one. Whether the address is free is looked
/// at only when a mail would go to it, so that nothing here tells.
pub async fn start(user: &User, email: &str) -> laravel::Result<AccountChange> {
    // An address nobody has proved cannot be asked to agree.
    let stage = match user.email_verified_at {
        Some(_) => ChangeStage::AwaitOld,
        None => ChangeStage::AwaitNew,
    };

    open(user, "email", stage, email).await
}

async fn open(user: &User, kind: &str, stage: ChangeStage, new: &str) -> laravel::Result<AccountChange> {
    let hours = laravel::config().section::<SecurityConfig>().email_change_hours.max(1);

    let change = db::transaction(async |_| {
        cancel_open(user.id).await?;
        create!(AccountChange {
            public_id: str::random(32),
            user_id: user.id,
            kind: kind,
            stage: stage.as_str(),
            old_value: user.email.clone(),
            new_value: new,
            code_version: 1_i64,
            code_sent_at: now(),
            expires_at: now() + hours.hours(),
        })
        .await
    })
    .await?;
    send_code(&change).await?;

    Ok(change)
}

/// Mails a new code, which ends the one before it.
pub async fn resend(change: &AccountChange) -> laravel::Result<()> {
    if !is_open(change) {
        return Ok(());
    }
    let changed = update!(
        AccountChange::query()
            .filter(AccountChange::id.eq(change.id))
            .filter(AccountChange::stage.eq(change.stage.clone()))
            .filter(AccountChange::code_version.eq(change.code_version)) {
            code_version: change.code_version + 1,
            code_sent_at: now(),
        }
    )
    .await?;
    if changed == 1 {
        send_code(&AccountChange::find_or_fail(change.id).await?).await?;
    }

    Ok(())
}

/// What a submitted code led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The present address agreed; the new one has its code now.
    OldConfirmed,
    Completed,
    Wrong,
    /// The code ran out.
    Stale,
    /// The change is over, whatever ended it.
    Closed,
    /// The new address could not be taken.
    Failed,
}

/// The browser a completion comes from, which stays signed in.
pub struct Keep<'a> {
    pub session: Option<&'a str>,
    pub device: Option<&'a str>,
}

pub async fn confirm(change: &AccountChange, code: &str, keep: Keep<'_>) -> laravel::Result<Outcome> {
    let Some(side) = side(change).filter(|_| is_open(change)) else {
        return Ok(Outcome::Closed);
    };
    if change.code_sent_at + minutes_a_code_lasts().minutes() <= now() {
        return Ok(Outcome::Stale);
    }
    if !codes::matches(code, &code_of(change, side)?) {
        return Ok(Outcome::Wrong);
    }

    // A backup address was proved when it was added: the present one agreeing is enough.
    if change.stage == ChangeStage::AwaitNew.as_str() || change.kind == "email_swap" {
        return complete(change, keep).await;
    }
    let advanced = update!(
        AccountChange::query()
            .filter(AccountChange::id.eq(change.id))
            .filter(AccountChange::stage.eq(ChangeStage::AwaitOld.as_str()))
            .filter(AccountChange::code_version.eq(change.code_version)) {
            stage: ChangeStage::AwaitNew.as_str(),
            old_confirmed_at: Some(now()),
            code_version: change.code_version + 1,
            code_sent_at: now(),
        }
    )
    .await?;
    if advanced != 1 {
        return Ok(Outcome::Closed);
    }
    send_code(&AccountChange::find_or_fail(change.id).await?).await?;

    Ok(Outcome::OldConfirmed)
}

/// Makes the new address the login of the same account, and ends what was signed in elsewhere.
async fn complete(change: &AccountChange, keep: Keep<'_>) -> laravel::Result<Outcome> {
    let (outcome, confirmed_first) = db::transaction(async |_| {
        // Claimed first: from here the write lock is held, so nobody takes the address meanwhile.
        let swapping = change.kind == "email_swap";
        let claimed = update!(
            AccountChange::query()
                .filter(AccountChange::id.eq(change.id))
                .filter(AccountChange::stage.eq(change.stage.clone()))
                .filter(AccountChange::code_version.eq(change.code_version)) {
                stage: ChangeStage::Completed.as_str(),
                old_confirmed_at: change.old_confirmed_at.or_else(|| swapping.then(now)),
                completed_at: Some(now()),
            }
        )
        .await?;
        if claimed != 1 {
            return Ok((Outcome::Closed, None));
        }
        let mut user = User::find_or_fail(change.user_id).await?;
        let was_verified = user.email_verified_at.is_some();
        // The login moved since, or the present address was never asked though it could be.
        let owner = user.id;
        let backup = || {
            AccountContact::query()
                .filter(AccountContact::user_id.eq(owner))
                .filter(AccountContact::kind.eq(BACKUP_EMAIL))
                .filter(AccountContact::value.eq(change.new_value.clone()))
        };
        let overtaken = user.email != change.old_value
            || (!swapping && change.old_confirmed_at.is_none() && was_verified)
            // A swap needs its backup address still there and still proved.
            || (swapping && !backup().filter(AccountContact::verified_at.is_not_null()).exists().await?);
        let refused = if overtaken {
            Some((ChangeStage::Cancelled, Outcome::Closed))
        } else if is_taken(&change.new_value, user.id).await? {
            Some((ChangeStage::Failed, Outcome::Failed))
        } else {
            None
        };
        if let Some((stage, outcome)) = refused {
            update!(
                AccountChange::query().filter(AccountChange::id.eq(change.id)) {
                    stage: stage.as_str(),
                    completed_at: None::<Timestamp>,
                }
            )
            .await?;

            return Ok((outcome, None));
        }

        email_verification::replace_address(&mut user, &change.new_value).await?;
        // An address that was never proved may be a stranger's, who gets no way back in.
        if was_verified {
            let days = laravel::config().section::<SecurityConfig>().email_revert_days.max(1);
            update!(
                AccountChange::query().filter(AccountChange::id.eq(change.id)) {
                    revert_until: Some(now() + (days * 24).hours()),
                }
            )
            .await?;
        }
        sessions::end_others(user.id, keep.session, Reason::EmailChanged).await?;
        // A remembered browser would otherwise walk back in without the new address.
        update!(
            LoginDevice::query()
                .filter(LoginDevice::user_id.eq(user.id))
                .filter(LoginDevice::device.ne(keep.device.unwrap_or_default())) {
                remember_revoked_at: Some(now()),
            }
        )
        .await?;
        push::detach_others(user.id, keep.device).await?;
        password_reset::cancel_open(user.id).await?;
        // The login is no backup of itself.
        backup().delete().await?;

        if was_verified {
            security::tell(&user, SecurityEvent::EmailReplaced).await?;
            let id = change.id;
            db::after_commit(async move || {
                SendReplacedNotice { change_id: id }.dispatch().await?;

                Ok(())
            })
            .await?;
        } else {
            security::note(&user, SecurityEvent::EmailReplaced).await?;
        }
        if swapping {
            // Told first, so that the address left hears of it once.
            create!(AccountContact {
                user_id: user.id,
                kind: BACKUP_EMAIL,
                value: change.old_value.clone(),
                verified_at: Some(now()),
                code_version: 1_i64,
            })
            .await?;
        }

        Ok::<_, laravel::Error>((Outcome::Completed, (!was_verified).then_some(user)))
    })
    .await?;
    if let Some(user) = confirmed_first {
        laravel::event::dispatch(EmailVerified { user }).await?;
    }

    Ok(outcome)
}
