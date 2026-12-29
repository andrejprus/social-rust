use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // How the reader has their feed laid out and what each card says, as JSON.
    tx.schema()
        .alter("feed_preferences", |table| {
            table.string("view").default("{}");
        })
        .await
}
