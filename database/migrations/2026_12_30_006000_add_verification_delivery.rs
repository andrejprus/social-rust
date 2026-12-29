use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // `queued_at` stands while an email waits for the worker, `delivered_at` says it left.
    tx.schema()
        .alter("email_verifications", |table| {
            table.timestamp("queued_at").nullable();
            table.timestamp("delivered_at").nullable();
        })
        .await
}
