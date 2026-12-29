use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The same picture uploaded twice has the same hash: repeats are found by it.
    tx.schema()
        .alter("media_assets", |table| {
            table.string("content_hash").nullable();
        })
        .await?;
    // What a reader decided about stacks of repeats. Nobody else reads it.
    tx.schema()
        .create("feed_choices", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // `split`, `prefer`, `allow_copies`, `expanded` or `hide_shell`.
            table.string("kind");
            // What the repeats have in common, or `author:<id>` for all copies by one.
            table.string("cluster_key");
            // The post the choice was made on.
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["user_id", "kind", "cluster_key", "post_id"]);
        })
        .await
}
