//! Registrations that were not confirmed by their deadline. The deadline is the one stored with
//! the account when it was made; an account without one is never taken.

use laravel::db;
use laravel::time::Timestamp;

use super::EmailVerification;
use crate::domain::{accounts, password_reset};
use crate::models::{Comment, Post, Profile, User};

const BATCH: u64 = 100;

/// What a run found and did, in numbers only.
#[derive(Debug, Default)]
pub struct Sweep {
    /// Unconfirmed accounts past their deadline.
    pub due: u64,
    /// Of those, the ones a run may remove.
    pub removable: u64,
    /// Left for a person to look at: not made by registration, confirmed before, blocked, or
    /// holding things others may rely on.
    pub kept: u64,
    pub removed: u64,
    pub failed: u64,
    /// Unconfirmed accounts with no deadline, which nothing here will ever remove.
    pub undated: u64,
    /// The earliest deadline among those due, which shows how far behind the clearing is.
    pub oldest: Option<Timestamp>,
}

/// Why an account that is due must not be removed by itself.
async fn is_protected(user: &User) -> laravel::Result<bool> {
    let made_here = EmailVerification::query()
        .filter(EmailVerification::user_id.eq(user.id))
        .filter(EmailVerification::registered_at.is_not_null())
        .filter(EmailVerification::first_verified_at.is_null())
        .exists()
        .await?;

    Ok(!made_here
        || user.is_frozen()
        || Profile::query().filter(Profile::user_id.eq(user.id)).exists().await?
        || Post::query().filter(Post::author_id.eq(user.id)).exists().await?
        || Comment::query()
            .filter(Comment::author_id.eq(Some(user.id)))
            .exists()
            .await?)
}

/// Removes one account if it is still due and unprotected at the moment of removing.
async fn remove(user: &User, cutoff: Timestamp) -> laravel::Result<bool> {
    let mut files = accounts::files_of(user).await?;
    let removed = db::transaction(async |_| {
        let still = User::query()
            .filter(User::id.eq(user.id))
            .filter(User::email_verified_at.is_null())
            .filter(User::pending_until.le(Some(cutoff)));
        let Some(user) = still.first().await? else {
            return Ok::<_, laravel::Error>(false);
        };
        if is_protected(&user).await? {
            return Ok(false);
        }
        password_reset::cancel_open(user.id).await?;
        accounts::release(user.id, &mut files).await?;
        // The count takes in the rows that go with the account, so it says only whether one went.
        // An error undoes the release, which must not stand on its own.
        let gone = User::query()
            .filter(User::id.eq(user.id))
            .filter(User::email_verified_at.is_null())
            .delete()
            .await?;
        if gone == 0 {
            return Err(laravel::Error::msg("an unconfirmed account could not be removed"));
        }

        Ok(true)
    })
    .await?;
    // The account is gone either way; files that stay are named for someone to remove.
    if removed {
        let kept = format!("{files:?}");
        if let Err(error) = accounts::delete_files(files).await {
            tracing::error!(user_id = user.id, files = %kept, %error, "files of a removed account stay");
        }
    }

    Ok(removed)
}

/// Goes through the accounts due at the start of the run, a batch at a time; one that fails is
/// counted and the others go on.
async fn sweep(delete: bool) -> laravel::Result<Sweep> {
    let cutoff = laravel::now().timestamp();
    let mut report = Sweep {
        undated: User::query()
            .filter(User::pending_until.is_null())
            .filter(User::email_verified_at.is_null())
            .count()
            .await?,
        ..Sweep::default()
    };
    let mut after = 0;
    loop {
        let batch = User::query()
            .filter(User::pending_until.le(Some(cutoff)))
            .filter(User::email_verified_at.is_null())
            .filter(User::id.gt(after))
            .order_by(User::id)
            .limit(BATCH)
            .get()
            .await?;
        let mut seen = 0;
        for user in batch.into_iter() {
            seen += 1;
            after = user.id;
            report.due += 1;
            report.oldest = report.oldest.into_iter().chain(user.pending_until).min();
            match is_protected(&user).await {
                Ok(false) => {}
                Ok(true) => {
                    report.kept += 1;
                    continue;
                }
                Err(error) => {
                    tracing::warn!(user_id = user.id, %error, "an unconfirmed account could not be checked");
                    report.failed += 1;
                    continue;
                }
            }
            report.removable += 1;
            if !delete {
                continue;
            }
            match remove(&user, cutoff).await {
                Ok(true) => report.removed += 1,
                Ok(false) => {}
                Err(error) => {
                    tracing::warn!(user_id = user.id, %error, "an unconfirmed account stays for the next run");
                    report.failed += 1;
                }
            }
        }
        if seen < BATCH {
            return Ok(report);
        }
    }
}

/// What `purge_unverified` would do. Reads only.
pub async fn count_unverified() -> laravel::Result<Sweep> {
    sweep(false).await
}

/// Removes what is due. Only ever on an explicit order: no retention period has been approved.
pub async fn purge_unverified() -> laravel::Result<Sweep> {
    sweep(true).await
}
