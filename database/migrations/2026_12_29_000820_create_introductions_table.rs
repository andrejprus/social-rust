use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One row per pair of people introduced, whoever did it. The smaller id first.
    tx.schema()
        .create("introductions", |table| {
            table.id();
            table.foreign_id("introducer_id").references("users").cascade_on_delete();
            table.foreign_id("first_id").references("users").cascade_on_delete();
            table.foreign_id("second_id").references("users").cascade_on_delete();
            table.boolean("first_answer").nullable();
            table.boolean("second_answer").nullable();
            table.string("status");
            table.timestamp("expires_at");
            table.timestamps();

            table.unique(["first_id", "second_id"]);
            table.index(["second_id", "status"]);
            table.index(["introducer_id"]);
        })
        .await
}
