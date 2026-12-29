use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("media_assets", |table| {
            // When the last post stopped naming the picture: the sweep counts from here, not
            // from the upload, so that an undo still finds the file.
            table.timestamp("loose_since").nullable();
        })
        .await
}
