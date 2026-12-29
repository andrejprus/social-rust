use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("handle_histories", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("handle");
            table.timestamps();

            table.index(["handle"]);
        })
        .await
}
