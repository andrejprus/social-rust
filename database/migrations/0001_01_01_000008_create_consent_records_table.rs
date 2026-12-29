use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("consent_records", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("document");
            table.string("version");
            table.timestamps();

            table.index(["user_id", "document"]);
        })
        .await
}
