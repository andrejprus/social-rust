//! What the owner of a left address can do about the change, and what protects the account after.

use laravel::model::update;
use laravel::time::{Timestamp, ToSpan};
use laravel::{db, str};

use super::{cancel_open, now};
use crate::domain::email_verification;
use crate::domain::notifications::push;
use crate::domain::password_reset;
use crate::domain::passwords::{Secret, hashing};
use crate::domain::security::{self, SecurityEvent};
use crate::domain::sessions::{self, Reason};
use crate::models::{AccountChange, AccountContact, ChangeStage, LoginDevice, SecurityNotice, User};

/// Hours after a dispute during which credentials stay as they are.
const FREEZE_HOURS: i64 = 24;

/// Until when the account's credentials cannot be changed, while they cannot.
pub fn frozen_until(user: &User) -> Option<Timestamp> {
    user.credentials_frozen_until.filter(|until| *until > now())
}

/// An address somebody left is kept for them while they can still take it back.
pub async fn is_reserved(address: &str, except: Option<u64>) -> laravel::Result<bool> {
    let mut query = AccountChange::query()
        .filter(AccountChange::old_value.eq(address))
        .filter(AccountChange::stage.eq(ChangeStage::Completed.as_str()))
        .filter(AccountChange::revert_until.gt(Some(now())));
    if let Some(except) = except {
        query = query.filter(AccountChange::user_id.ne(except));
    }

    query.exists().await
}

/// The change a dispute link names, while it can still be disputed.
pub async fn disputable(public_id: &str) -> laravel::Result<Option<AccountChange>> {
    AccountChange::query()
        .filter(AccountChange::public_id.eq(public_id))
        .filter(AccountChange::stage.eq(ChangeStage::Completed.as_str()))
        .filter(AccountChange::revert_until.gt(Some(now())))
        .first()
        .await
}

/// Gives the account back to the address the change left: the password stops working, everybody
/// is signed out and credentials are frozen for a while. Returns the account, or `None` where
/// there is nothing left to dispute. The caller mails the reset link afterwards.
pub async fn dispute(public_id: &str) -> laravel::Result<Option<User>> {
    let Some(change) = disputable(public_id).await? else {
        return Ok(None);
    };
    // Nobody knows it, the other party included. Hashed outside the write lock.
    let unusable = hashing::make(&Secret::from(str::random(64))).await?;

    db::transaction(async |_| {
        let claimed = update!(
            AccountChange::query()
                .filter(AccountChange::id.eq(change.id))
                .filter(AccountChange::stage.eq(ChangeStage::Completed.as_str()))
                .filter(AccountChange::revert_until.gt(Some(now()))) {
                stage: ChangeStage::Disputed.as_str(),
                disputed_at: Some(now()),
            }
        )
        .await?;
        if claimed != 1 {
            return Ok(None);
        }
        cancel_open(change.user_id).await?;
        // Later changes were made by whoever made this one: they and their reservations go.
        update!(
            AccountChange::query()
                .filter(AccountChange::user_id.eq(change.user_id))
                .filter(AccountChange::id.gt(change.id))
                .filter(AccountChange::stage.eq(ChangeStage::Completed.as_str())) {
                stage: ChangeStage::Cancelled.as_str(),
                cancelled_at: Some(now()),
                revert_until: None::<Timestamp>,
            }
        )
        .await?;

        let mut user = User::find_or_fail(change.user_id).await?;
        email_verification::replace_address(&mut user, &change.old_value).await?;
        let two_factor_is_newer = SecurityNotice::query()
            .filter(SecurityNotice::user_id.eq(user.id))
            .filter(SecurityNotice::kind.eq(SecurityEvent::TwoFactorEnabled.kind()))
            .filter(SecurityNotice::created_at.ge(change.created_at))
            .exists()
            .await?;
        update!(
            User::query().filter(User::id.eq(user.id)) {
                password: unusable.clone(),
                remember_token: None,
                credentials_frozen_until: Some(now() + FREEZE_HOURS.hours()),
            }
        )
        .await?;
        if two_factor_is_newer {
            update!(User::query().filter(User::id.eq(user.id)) { two_factor: None }).await?;
        }
        sessions::end_others(user.id, None, Reason::Disputed).await?;
        update!(
            LoginDevice::query().filter(LoginDevice::user_id.eq(user.id)) {
                remember_revoked_at: Some(now()),
            }
        )
        .await?;
        push::detach_others(user.id, None).await?;
        // Ways in that appeared since the change began, and the one that is the login again.
        AccountContact::query()
            .filter(AccountContact::user_id.eq(user.id))
            .filter(
                AccountContact::created_at.ge(change.created_at) | AccountContact::value.eq(change.old_value.clone()),
            )
            .delete()
            .await?;
        password_reset::cancel_open(user.id).await?;
        let user = User::find_or_fail(user.id).await?;
        security::tell(&user, SecurityEvent::EmailDisputed).await?;

        Ok(Some(user))
    })
    .await
}
