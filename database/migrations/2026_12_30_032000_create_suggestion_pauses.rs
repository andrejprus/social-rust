use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Two people neither of whom is to be suggested to the other until a date.
    tx.schema()
        .create("suggestion_pauses", |table| {
            table.id();
            table.foreign_id("min_user_id").references("users").cascade_on_delete();
            table.foreign_id("max_user_id").references("users").cascade_on_delete();
            table.date("until");
            table.timestamps();

            table.unique(["min_user_id", "max_user_id"]);
            table.index(["max_user_id"]);
        })
        .await
}
