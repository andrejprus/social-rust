use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("navigation_preferences", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // Module keys in the owner's order, separated by commas.
            table.string("pinned").default("");
            table.boolean("sidebar_collapsed").default(false);
            table.string("sidebar_width").default("standard");
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await
}
