use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The owner's own picture of a set, with what it shows. Copies of a set share the file.
    tx.schema()
        .alter("feed_sets", |table| {
            table.string("cover_path").nullable().index();
            table.string("cover_alt").nullable();
        })
        .await
}
