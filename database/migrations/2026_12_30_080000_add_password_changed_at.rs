use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Null means it has not changed since before this was recorded.
    tx.schema()
        .alter("users", |table| {
            table.timestamp("password_changed_at").nullable();
        })
        .await
}
