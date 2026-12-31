//! The one place a password is checked against its stored hash and written in a newer form.

use laravel::db;
use laravel::hash::{self, Password, PasswordHash};
use laravel::model::update;

use crate::domain::notifications::push;
use crate::domain::sessions::{self, Reason};
use crate::models::User;

/// Whether the password opens the account that holds `stored`. A check against nothing, or against
/// a hash made more cheaply than today's, takes as long as one against a current hash.
pub async fn verify(password: &Password, stored: Option<&PasswordHash>) -> bool {
    let Some(stored) = stored else {
        spend(password).await;
        return false;
    };
    if !needs_upgrade(stored) {
        return hash::check(password, stored).await;
    }

    tokio::join!(hash::check(password, stored), spend(password)).0
}

async fn spend(password: &Password) {
    // Only the time matters: what cannot be hashed cannot match either.
    let _ = hash::make(password).await;
}

/// Whether the hash should be written again. Only ever towards the configured cost, so that a
/// server set lower never weakens what another one wrote.
pub fn needs_upgrade(stored: &PasswordHash) -> bool {
    let rounds = laravel::config().hashing.rounds;

    cost(stored.as_str()).is_some_and(|cost| cost < rounds)
}

fn cost(stored: &str) -> Option<u32> {
    ["$2y$", "$2b$", "$2a$"]
        .iter()
        .find_map(|prefix| stored.strip_prefix(prefix))?
        .split('$')
        .next()?
        .parse()
        .ok()
}

/// What of the request at hand stays signed in when the other browsers are not.
#[derive(Default)]
pub struct Keep<'a> {
    pub session: Option<&'a str>,
    pub device: Option<&'a str>,
}

/// The account as it now stands, after `password` was verified against `user` and every step of
/// signing in has passed: written again in the newer form where that is due, and `None` where the
/// account went away or the password was changed meanwhile.
pub async fn renew(user: User, password: &Password, keep: Keep<'_>) -> laravel::Result<Option<User>> {
    let mut written = None;
    if needs_upgrade(&user.password) {
        match rewrite(&user, password, &keep).await {
            Ok(new) => written = new,
            // The old form still opens the account, and the next sign-in tries again.
            Err(error) => tracing::warn!(user_id = user.id, %error, "a password hash was not renewed"),
        }
    }
    let Some(fresh) = User::find(user.id).await? else {
        return Ok(None);
    };
    let expected = written.as_ref().unwrap_or(&user.password);
    if fresh.password != *expected && !verify(password, Some(&fresh.password)).await {
        return Ok(None);
    }

    Ok(Some(fresh))
}

/// Replaces the hash only while it is still the one that was verified, so that a password changed
/// or reset in between is never overwritten with the old one. The new hash ends the other
/// sessions and remembered browsers of the account, which their records have to say.
///
/// Neither the date of the last password change nor the owner's notices are touched: the password
/// is the same.
async fn rewrite(user: &User, password: &Password, keep: &Keep<'_>) -> laravel::Result<Option<PasswordHash>> {
    // Slow on purpose, so it is done before the database is held.
    let new = hash::make(password).await?;
    let stored = db::transaction(async |_| {
        let changed = update!(
            User::query().filter(User::id.eq(user.id) & User::password.eq(user.password.clone())) {
                password: new.clone(),
            }
        )
        .await?;
        if changed == 1 {
            sessions::end_others(user.id, keep.session, Reason::StorageUpdated).await?;
        }

        Ok(changed == 1)
    })
    .await?;
    if !stored {
        return Ok(None);
    }
    tracing::info!(
        user_id = user.id,
        rounds = laravel::config().hashing.rounds,
        "password hash renewed"
    );
    push::detach_others(user.id, keep.device).await?;

    Ok(Some(new))
}
