use laravel::db::col;
use laravel::prelude::*;
use laravel::time::ToSpan;

use super::EmailVerification;
use crate::http::handlers::profile::delete_avatar_file;
use crate::models::User;

/// Removes accounts that registered more than `days` ago and never confirmed any address.
pub async fn purge_unverified(days: i64) -> laravel::Result<u64> {
    laravel::abort_unless(days >= 1, 422)?;

    let cutoff = laravel::now().minus(days.days()).timestamp();
    let abandoned = EmailVerification::query()
        .filter(EmailVerification::registered_at.lt(Some(cutoff)))
        .filter(EmailVerification::first_verified_at.is_null())
        .get()
        .await?;
    let mut purged = 0;

    for record in abandoned {
        let Some(user) = User::find(record.user_id).await? else {
            continue;
        };
        // The condition is repeated here in case the address was confirmed meanwhile.
        let removed = User::query()
            .filter(User::id.eq(user.id))
            // An address changed since the selection means it was confirmed once.
            .filter(User::email.eq(record.email.clone()))
            .filter(User::email_verified_at.is_null())
            .delete()
            .await?;
        if removed == 1 {
            laravel::db::table("sessions")
                .filter(col("user_id").eq(user.id))
                .delete()
                .await?;
            delete_avatar_file(user.avatar.clone()).await?;
            purged += 1;
        }
    }

    Ok(purged)
}
