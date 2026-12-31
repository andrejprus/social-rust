use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The clearing of unconfirmed registrations looks them up by their deadline.
    tx.schema()
        .alter("users", |table| {
            table.index(["pending_until"]);
        })
        .await
}
