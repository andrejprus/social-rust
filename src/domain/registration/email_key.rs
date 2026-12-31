//! Giving every stored account the key of its address.

use std::collections::BTreeMap;

use laravel::model::update;

use super::normalize_email;
use crate::domain::email_verification::EmailVerification;
use crate::models::User;

const BATCH: u64 = 200;

/// The accounts that would share a key, by their IDs only: no address leaves the database.
pub async fn email_key_collisions() -> laravel::Result<Vec<Vec<u64>>> {
    let mut keys: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let mut after = 0;
    loop {
        let users = User::query()
            .filter(User::id.gt(after))
            .order_by(User::id)
            .limit(BATCH)
            .get()
            .await?;
        let Some(last) = users.iter().last() else { break };
        after = last.id;
        for user in users.iter() {
            keys.entry(normalize_email(&user.email)).or_default().push(user.id);
        }
    }

    Ok(keys.into_values().filter(|ids| ids.len() > 1).collect())
}

/// Writes the key of every account that has none, in batches, so that a run that was cut short
/// goes on from where it stopped. The address is brought to the same form, as sign-in looks it
/// up by that. Nothing is merged: collisions stop the run before the first write.
pub async fn backfill_email_keys() -> laravel::Result<u64> {
    let collisions = email_key_collisions().await?;
    if !collisions.is_empty() {
        return Err(laravel::Error::msg(format!(
            "accounts with one address between them, to be resolved by hand, by ID: {collisions:?}"
        )));
    }

    let mut written = 0;
    loop {
        let users = User::query()
            .filter(User::email_key.eq(""))
            .order_by(User::id)
            .limit(BATCH)
            .get()
            .await?;
        if users.is_empty() {
            return Ok(written);
        }
        for user in users.iter() {
            let key = normalize_email(&user.email);
            if key != user.email {
                update!(
                    EmailVerification::query().filter(EmailVerification::user_id.eq(user.id)) {
                        email: &key,
                    }
                )
                .await?;
            }
            written += update!(
                User::query().filter(User::id.eq(user.id)) {
                    email: &key,
                    email_key: &key,
                }
            )
            .await?;
        }
    }
}
