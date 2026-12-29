use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Which discussions and branches an account follows or keeps quiet.
    tx.schema()
        .create("thread_follows", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            // The first reply of the branch; nought for the whole discussion.
            table.big_integer("root_id");
            // `follow` or `mute`.
            table.string("mode");
            table.boolean("until_solved");
            table.boolean("notify_outcome");
            table.timestamps();

            table.unique(["user_id", "post_id", "root_id"]);
            table.index(["post_id", "root_id"]);
        })
        .await
}
