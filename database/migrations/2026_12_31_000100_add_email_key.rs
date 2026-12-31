use laravel::db::Transaction;

use crate::domain::registration;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("email_key").default("");
        })
        .await?;
    // Stops here, with nothing changed, if two accounts share a key.
    registration::backfill_email_keys().await?;
    // Never empty from here on: two empty keys would collide.
    tx.schema()
        .alter("users", |table| {
            table.unique(["email_key"]);
        })
        .await
}
