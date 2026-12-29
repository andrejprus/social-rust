use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("post_block_usages", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("block_type");
            table.big_integer("uses").default(0);

            table.unique(["user_id", "block_type"]);
        })
        .await
}
