use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Until this day a friend is not offered for writing to again.
    tx.schema()
        .alter("relationship_prefs", |table| {
            table.date("reconnect_after").nullable();
        })
        .await
}
