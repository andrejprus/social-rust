use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The address a page declares as its own, so that two ways to one page stack in the feed.
    tx.schema()
        .alter("link_cards", |table| {
            table.text("declared_url").nullable();
        })
        .await
}
