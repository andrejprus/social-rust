//! Giving every stored account the key of its address.

use std::collections::BTreeMap;

use laravel::db::{self, col};
use laravel::model::update;

use super::normalize_email;
use crate::domain::email_verification::EmailVerification;
use crate::models::User;

const BATCH: u64 = 200;

/// The IDs and addresses of accounts, read by name: a migration runs this while the table does
/// not have the later columns of the model yet.
async fn addresses(after: u64, keyless: bool) -> laravel::Result<Vec<(i64, String)>> {
    let mut query = db::table("users")
        .select(["id", "email"])
        .filter(col("id").gt(after))
        .order_by(col("id"))
        .limit(BATCH);
    if keyless {
        query = query.filter(col("email_key").eq(""));
    }

    query.get().await
}

/// The accounts that would share a key, by their IDs only: no address leaves the database.
pub async fn email_key_collisions() -> laravel::Result<Vec<Vec<u64>>> {
    let mut keys: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let mut after = 0;
    loop {
        let users = addresses(after, false).await?;
        let Some((last, _)) = users.last() else { break };
        after = u64::try_from(*last)?;
        for (id, email) in &users {
            keys.entry(normalize_email(email))
                .or_default()
                .push(u64::try_from(*id)?);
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
        let users = addresses(0, true).await?;
        if users.is_empty() {
            return Ok(written);
        }
        for (id, email) in users {
            let id = u64::try_from(id)?;
            let key = normalize_email(&email);
            if key != email {
                update!(
                    EmailVerification::query().filter(EmailVerification::user_id.eq(id)) {
                        email: &key,
                    }
                )
                .await?;
            }
            written += update!(
                User::query().filter(User::id.eq(id)) {
                    email: &key,
                    email_key: &key,
                }
            )
            .await?;
        }
    }
}
