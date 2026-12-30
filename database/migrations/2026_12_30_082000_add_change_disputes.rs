use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A finished change can be disputed from the address it left until `revert_until`.
    tx.schema()
        .alter("account_changes", |table| {
            table.timestamp("revert_until").nullable();
            table.timestamp("disputed_at").nullable();
        })
        .await?;
    tx.schema()
        .alter("account_changes", |table| {
            table.index(["old_value", "revert_until"]);
        })
        .await?;
    // While set, what the account is entered with cannot be changed.
    tx.schema()
        .alter("users", |table| {
            table.timestamp("credentials_frozen_until").nullable();
        })
        .await
}
