use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The priorities of the reader's own order, the ones before the last change and a second
    // set to compare with, each as JSON.
    tx.schema()
        .alter("feed_preferences", |table| {
            table.string("ranking").default("{}");
            table.string("ranking_previous").nullable();
            table.string("ranking_alt").nullable();
        })
        .await?;
    // An order that is not by time is worked out once and kept, so that positions stay where
    // the reader left them while they read.
    tx.schema()
        .create("feed_windows", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("token");
            // The feed, the filters and the order it was made for.
            table.string("list_key");
            // The posts in their order, each with why it stands there, as JSON.
            table.text("entries");
            // Where the next stretch of older posts starts.
            table.timestamp("rest_at").nullable();
            table.big_integer("rest_id").nullable();
            table.timestamp("slice_at");
            table.timestamp("expires_at");
            table.timestamps();

            table.unique(["token"]);
            table.index(["user_id", "list_key"]);
            table.index(["expires_at"]);
        })
        .await
}
