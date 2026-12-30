use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Where a member stands in the introduction. An account without a row is never shown it
    // unasked.
    tx.schema()
        .create("welcome_states", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("step").default("hello");
            // Comma-separated keys of the steps gone through.
            table.string("done").default("");
            table.string("return_to").default("feed");
            // The member chose to have nothing in the feed for now.
            table.boolean("empty_feed").default(false);
            table.timestamp("opened_at").nullable();
            table.timestamp("skipped_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await
}
