use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::ToSpan;

use super::EmailVerification;
use crate::domain::comments;
use crate::domain::handles;
use crate::domain::media;
use crate::domain::posts::cards;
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
        let mut pictures = media::files_of(user.id).await?;
        pictures.extend(cards::covers_of(user.id).await?);
        let removed = db::transaction(async |_| {
            // Checked again here in case the address was confirmed meanwhile. An address
            // changed since the selection means it was confirmed once.
            let account = || {
                User::query()
                    .filter(User::id.eq(user.id))
                    .filter(User::email.eq(record.email.clone()))
                    .filter(User::email_verified_at.is_null())
            };
            if account().first().await?.is_none() {
                return Ok(false);
            }
            handles::retire(user.id).await?;
            comments::write::retire_author(user.id).await?;

            Ok(account().delete().await? == 1)
        })
        .await?;
        if removed {
            db::table("sessions")
                .filter(col("user_id").eq(user.id))
                .delete()
                .await?;
            delete_avatar_file(user.avatar.clone()).await?;
            media::delete_files(pictures).await?;
            purged += 1;
        }
    }

    Ok(purged)
}
