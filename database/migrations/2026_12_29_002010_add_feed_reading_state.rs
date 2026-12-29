use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Shown is not read: a post that was on the screen, one that was read and one the reader
    // wants back among the unread are three different things.
    tx.schema()
        .alter("feed_reads", |table| {
            table.timestamp("shown_at").nullable();
            table.timestamp("read_at").nullable();
            table.boolean("forced_unread").default(false);
            // Taken out of the history without forgetting that it was read.
            table.boolean("in_history").default(true);
            table.index(["user_id", "shown_at"]);
        })
        .await?;
    // What was read through in one feed, by the time the posts came out.
    tx.schema()
        .create("feed_read_ranges", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("tab");
            table.timestamp("from_at");
            table.timestamp("to_at");
            table.timestamps();

            table.index(["user_id", "tab"]);
        })
        .await?;
    // The order in which posts changed, for pages that are open. It names posts only: who may
    // read them is asked when it is read.
    tx.schema()
        .create("feed_changes", |table| {
            table.id();
            table.big_integer("post_id");
            table.string("kind");
            table.timestamps();

            table.index(["post_id"]);
            table.index(["created_at"]);
        })
        .await?;
    tx.schema()
        .alter("feed_preferences", |table| {
            table.boolean("history_private").default(false);
            // Days a post stays in the history; nought keeps it until it is taken out.
            table.integer("history_days").default(90);
            // Everything that came out up to this moment counts as read.
            table.timestamp("read_before").nullable();
            // Posts after which the feed asks before going on; nought never asks.
            table.integer("session_limit").default(100);
            table.boolean("keys").default(true);
            table.string("zone").default("UTC");
        })
        .await
}
