use laravel::db::{self, Condition};
use laravel::prelude::*;
use laravel::time::ToSpan;

use super::EmailVerification;
use crate::domain::accounts;
use crate::models::User;

/// Registrations made more than `days` ago that never confirmed any address.
async fn abandoned(days: i64) -> laravel::Result<Vec<EmailVerification>> {
    laravel::abort_unless(days >= 1, 422)?;

    let cutoff = laravel::now().minus(days.days()).timestamp();

    EmailVerification::query()
        .filter(EmailVerification::registered_at.lt(Some(cutoff)))
        .filter(EmailVerification::first_verified_at.is_null())
        .get()
        .await
}

/// The account a registration would take with it. An address changed since the registration
/// means it was confirmed once.
fn unconfirmed(record: &EmailVerification) -> Condition {
    User::id.eq(record.user_id) & User::email.eq(record.email.clone()) & User::email_verified_at.is_null()
}

/// How many accounts `purge_unverified` would remove. Reads only.
pub async fn count_unverified(days: i64) -> laravel::Result<u64> {
    let mut count = 0;
    for record in abandoned(days).await? {
        if User::query().filter(unconfirmed(&record)).exists().await? {
            count += 1;
        }
    }

    Ok(count)
}

/// Removes accounts that registered more than `days` ago and never confirmed any address. Only
/// ever on an explicit order: no retention period has been approved.
pub async fn purge_unverified(days: i64) -> laravel::Result<u64> {
    let mut purged = 0;

    for record in abandoned(days).await? {
        let Some(user) = User::find(record.user_id).await? else {
            continue;
        };
        let mut files = accounts::files_of(&user).await?;
        let removed = db::transaction(async |_| {
            // Checked again here in case the address was confirmed meanwhile.
            if User::query().filter(unconfirmed(&record)).first().await?.is_none() {
                return Ok(false);
            }
            accounts::release(user.id, &mut files).await?;

            // The count takes in the rows that go with the account, so it says only whether one
            // went. An error undoes the release, which must not stand on its own.
            if User::query().filter(unconfirmed(&record)).delete().await? == 0 {
                return Err(laravel::Error::msg("an unconfirmed account could not be removed"));
            }

            Ok(true)
        })
        .await?;
        if removed {
            accounts::delete_files(files).await?;
            purged += 1;
        }
    }

    Ok(purged)
}
