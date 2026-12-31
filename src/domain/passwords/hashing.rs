//! The one place a password is checked against its stored hash and written in a newer form.

use laravel::auth::events::PasswordUpdated;
use laravel::db;
use laravel::hash::{MAX_PASSWORD_BYTES, PasswordHash};
use laravel::model::update;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use laravel::{lang, time::ToSpan};
use laravel_cache::rate_limit::Bucket;

use crate::domain::notifications::push;
use crate::domain::password_reset;
use crate::domain::passwords::{self, Secret, argon};
use crate::domain::sessions::{self, Reason};
use crate::models::User;

/// Tries of one account's present password within a minute.
const PRESENT_TRIES: u32 = 5;

/// What a stored hash turns out to be. Every other text opens nothing and is left as it is.
enum Stored {
    Bcrypt,
    Argon(Box<argon::Record>),
    Unreadable,
}

/// A bcrypt hash of more work than this, or than the configured cost, is not checked.
const MAX_BCRYPT_COST: u32 = 16;

/// The cost the older hashes were written with. No check spends less on bcrypt, so that lowering
/// the configured cost cannot make an unknown name answer sooner than an account.
const LEGACY_BCRYPT_COST: u32 = 12;

fn read(stored: &PasswordHash) -> Stored {
    if let Some(record) = argon::record(stored.as_str()) {
        return Stored::Argon(Box::new(record));
    }
    match cost(stored.as_str()) {
        Some(cost) if cost <= MAX_BCRYPT_COST.max(laravel::config().hashing.rounds) => Stored::Bcrypt,
        _ => Stored::Unreadable,
    }
}

/// Whether the password opens the account that holds `stored`. A check against nothing, or against
/// either form of hash, does the same work, so that the time taken tells nothing about the account.
/// An error means that it could not be found out, not that the password is wrong.
pub async fn verify(password: &Secret, stored: Option<&PasswordHash>) -> laravel::Result<bool> {
    let record = stored.map(|stored| (read(stored), stored.as_str().to_owned()));
    if matches!(record, Some((Stored::Unreadable, _))) {
        tracing::warn!("a stored password hash cannot be checked");
    }
    let password = owned(password);
    // Read here: the work below runs where the settings cannot be reached.
    let cost = laravel::config().hashing.rounds.max(LEGACY_BCRYPT_COST);

    // Both kinds of work go one after the other into one slot, so the slots bound all of it.
    argon::run(move || match record {
        Some((Stored::Bcrypt, stored)) => {
            let matches = check_bcrypt(&password, &stored, cost);
            argon::spend(&password);
            matches
        }
        Some((Stored::Argon(record), _)) => {
            spend_bcrypt(&password, cost);
            argon::matches(&password, &record)
        }
        _ => {
            spend_bcrypt(&password, cost);
            argon::spend(&password);
            false
        }
    })
    .await
}

fn owned(password: &Secret) -> String {
    password.as_str().to_owned()
}

fn check_bcrypt(password: &str, stored: &str, floor: u32) -> bool {
    let matches = bcrypt::verify(password, stored).unwrap_or(false);
    // Only what is missing to one hash at the floor: a cost and each above it, up to the floor,
    // add up to exactly that.
    if let Some(cost) = cost(stored) {
        for missing in cost..floor {
            spend_bcrypt(password, missing);
        }
    }

    // bcrypt reads no further than this, so a longer one would be taken for its beginning.
    matches && password.len() <= MAX_PASSWORD_BYTES
}

fn spend_bcrypt(password: &str, cost: u32) {
    let read = &password.as_bytes()[..password.len().min(MAX_PASSWORD_BYTES)];
    // Only the time matters.
    let _ = bcrypt::hash(read, cost);
}

/// A new hash to store: Argon2id, over every byte of the password.
pub async fn make(password: &Secret) -> laravel::Result<PasswordHash> {
    argon::hash(owned(password)).await.map(PasswordHash::from)
}

/// Why the present password was not taken.
pub enum Refused {
    Wrong,
    /// Tried too often: seconds until the next try.
    Wait(u64),
}

impl Refused {
    pub fn message(&self) -> String {
        match self {
            Self::Wrong => lang::get!("credentials.wrong_password"),
            Self::Wait(seconds) => crate::domain::login::throttled_message(*seconds),
        }
    }
}

/// Checks the present password of a signed-in account, allowing only so many tries. Everything a
/// signed-in owner has to prove with the password comes through here.
pub async fn verify_present(user: &User, password: &Secret) -> laravel::Result<Option<Refused>> {
    let key = format!("password-present:{}", user.id);
    let limit = Limit::per(PRESENT_TRIES, 1.minutes());
    let taken = match Bucket::new(&key, limit).attempt().await? {
        Ok((_, taken)) => taken,
        Err(refused) => return Ok(Some(Refused::Wait(crate::domain::login::wait(&refused)))),
    };
    match verify(password, Some(&user.password)).await {
        Ok(true) => {}
        Ok(false) => return Ok(Some(Refused::Wrong)),
        Err(error) => {
            // A check that failed on our side decided nothing, so it costs no try.
            let _ = taken.give_back().await;
            return Err(error);
        }
    }
    rate_limit::clear(&key).await?;

    Ok(None)
}

/// Whether the hash should be written again: every bcrypt one, and an Argon2id one that costs less
/// than a new one. Never towards something cheaper.
pub fn needs_upgrade(stored: &PasswordHash) -> bool {
    match read(stored) {
        Stored::Bcrypt => true,
        Stored::Argon(record) => argon::is_below_current(&record),
        Stored::Unreadable => false,
    }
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
pub async fn renew(user: User, password: &Secret, keep: Keep<'_>) -> laravel::Result<Option<User>> {
    let mut written = None;
    if needs_upgrade(&user.password) {
        match rewrite(&user, password, Reason::StorageUpdated, &keep).await {
            Ok(new) => written = new,
            // The old form still opens the account, and the next sign-in tries again.
            Err(error) => tracing::warn!(user_id = user.id, %error, "a password hash was not renewed"),
        }
    }
    let Some(fresh) = User::find(user.id).await? else {
        return Ok(None);
    };
    let expected = written.as_ref().unwrap_or(&user.password);
    if fresh.password != *expected && !verify(password, Some(&fresh.password)).await? {
        return Ok(None);
    }

    Ok(Some(fresh))
}

/// The password in the form it should be stored in, for one that was just verified against
/// `user`; `None` where the stored form is current. It is slow, so it is made before the database
/// is held. Failing to make it costs nothing: the old form still opens the account.
pub async fn upgrade_of(user: &User, password: &Secret) -> Option<PasswordHash> {
    if !needs_upgrade(&user.password) {
        return None;
    }
    match make(password).await {
        Ok(new) => Some(new),
        Err(error) => {
            tracing::warn!(user_id = user.id, %error, "a password hash was not renewed");
            None
        }
    }
}

/// Within the caller's transaction: stores `new` only while the stored hash is still the one that
/// was verified, and ends the other sessions with it. The caller detaches their push
/// subscriptions once it is committed.
pub async fn store_upgrade(
    user: &User,
    new: &PasswordHash,
    keep: Option<&str>,
    reason: Reason,
) -> laravel::Result<bool> {
    let changed = update!(
        User::query().filter(User::id.eq(user.id) & User::password.eq(user.password.clone())) {
            password: new.clone(),
        }
    )
    .await?;
    if changed == 1 {
        sessions::end_others(user.id, keep, reason).await?;
    }

    Ok(changed == 1)
}

/// Stores a fresh hash of the same password, only while the stored one is still the one that was
/// verified, so that a password changed or reset in between is never overwritten with the old one.
/// The new hash ends the other sessions and remembered browsers of the account, whose records are
/// ended with `reason`. `None` where the stored hash had changed.
///
/// Neither the date of the last password change nor the owner's notices are touched: the password
/// is the same.
pub async fn rewrite(
    user: &User,
    password: &Secret,
    reason: Reason,
    keep: &Keep<'_>,
) -> laravel::Result<Option<PasswordHash>> {
    // Slow on purpose, so it is done before the database is held.
    let new = make(password).await?;
    let stored = db::transaction(async |_| store_upgrade(user, &new, keep.session, reason).await).await?;
    if !stored {
        return Ok(None);
    }
    tracing::info!(
        user_id = user.id,
        reason = reason.as_str(),
        "password hash written again"
    );
    detach_push(user.id, keep.device).await;

    Ok(Some(new))
}

/// Sets a new password for the signed-in owner of `user`, whose present one was verified against
/// it: the hash, the date, the reset links and the other sessions change together or not at all.
/// `None` where the stored hash had changed meanwhile.
pub async fn change(user: &User, new: &Secret, keep: &Keep<'_>) -> laravel::Result<Option<User>> {
    let hash = make(new).await?;
    let changed = db::transaction(async |_| {
        let changed = update!(
            User::query().filter(User::id.eq(user.id) & User::password.eq(user.password.clone())) {
                password: hash.clone(),
                password_changed_at: Some(Timestamp::from(laravel::now())),
            }
        )
        .await?;
        if changed != 1 {
            return Ok(None);
        }
        // The address or the handle may have changed while the hash was made. Read after the write
        // above, which holds them still until this is stored or undone.
        let stored = User::find_or_fail(user.id).await?;
        if passwords::matches_account(new.as_str(), &stored).await? {
            invalid!(password => lang::get!("password.same_as_login"));
        }
        password_reset::cancel_open(user.id).await?;
        sessions::end_others(user.id, keep.session, Reason::PasswordChanged).await?;

        Ok(Some(stored))
    })
    .await?;
    let Some(changed) = changed else {
        return Ok(None);
    };
    detach_push(user.id, keep.device).await;
    if let Err(error) = laravel::event::dispatch(PasswordUpdated { user: changed.clone() }).await {
        tracing::warn!(user_id = changed.id, %error, "the owner was not told of a new password");
    }

    Ok(Some(changed))
}

/// Once the new hash is stored nothing may fail the request: the owner would be signed out by the
/// hash and told that nothing happened.
pub async fn detach_push(user_id: u64, keep: Option<&str>) {
    if let Err(error) = push::detach_others(user_id, keep).await {
        tracing::warn!(user_id, %error, "push subscriptions were not detached");
    }
}
