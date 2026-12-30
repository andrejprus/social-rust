use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Where the reader stopped, kept for each feed apart.
    tx.schema()
        .alter("feed_preferences", |table| {
            table.text("last_posts").default("");
        })
        .await
}
