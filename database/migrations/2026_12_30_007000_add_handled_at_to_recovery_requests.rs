use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A request is open until an operator has dealt with it.
    tx.schema()
        .alter("recovery_requests", |table| {
            table.timestamp("handled_at").nullable();
        })
        .await
}
