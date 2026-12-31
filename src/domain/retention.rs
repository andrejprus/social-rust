//! How long the records of signing in are kept. Nothing still usable or still waiting is removed.

use laravel::time::{Timestamp, ToSpan};

use crate::config::accounts::AccountsConfig;
use crate::config::security::SecurityConfig;
use crate::domain::registration::receipt;
use crate::domain::sessions;
use crate::models::{AccountChange, DeviceSession, LoginDevice, PasswordReset, RecoveryRequest, SecurityNotice};

/// The longest a browser stays remembered. Forgetting it sooner would report it as new again and
/// take away its own allowance of attempts.
const REMEMBERED_DAYS: i64 = 60;

fn before(days: i64) -> Timestamp {
    Timestamp::from(laravel::now()) - (days.max(1) * 24).hours()
}

/// Returns how many records went.
pub async fn prune_sign_in_records() -> laravel::Result<u64> {
    let config = laravel::config();
    let kept = config.section::<AccountsConfig>();
    let mut pruned = 0;

    pruned += PasswordReset::query()
        .filter(PasswordReset::expires_at.lt(before(kept.password_reset_days)))
        .delete()
        .await?;
    pruned += RecoveryRequest::query()
        .filter(RecoveryRequest::handled_at.lt(Some(before(kept.recovery_request_days))))
        .delete()
        .await?;
    pruned += LoginDevice::query()
        .filter(LoginDevice::updated_at.lt(before(kept.login_device_days.max(REMEMBERED_DAYS + 1))))
        .delete()
        .await?;
    pruned += receipt::prune().await?;
    sessions::sweep(None).await?;
    let ended = before(config.section::<SecurityConfig>().session_record_days);
    pruned += DeviceSession::query()
        .filter(DeviceSession::revoked_at.lt(Some(ended)))
        .delete()
        .await?;
    pruned += SecurityNotice::query()
        .filter(SecurityNotice::created_at.lt(before(kept.security_notice_days)))
        .delete()
        .await?;

    // One that can still be disputed stays, whatever its age.
    let old = before(kept.security_notice_days);
    pruned += AccountChange::query()
        .filter(
            (AccountChange::revert_until.is_null() & AccountChange::created_at.lt(old))
                | AccountChange::revert_until.lt(Some(old)),
        )
        .delete()
        .await?;

    Ok(pruned)
}
