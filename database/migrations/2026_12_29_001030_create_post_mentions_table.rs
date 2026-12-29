use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("post_mentions", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("mention_key");
            table.string("label");
            table.string("status");
            table.timestamp("notified_at").nullable();
            table.timestamp("removed_at").nullable();
            table.timestamps();

            table.unique(["post_id", "user_id"]);
            table.unique(["mention_key"]);
            table.index(["user_id", "status"]);
        })
        .await
}
