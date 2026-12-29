use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Replies a reader put out of their own sight.
    tx.schema()
        .create("comment_hides", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("comment_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["user_id", "comment_id"]);
        })
        .await?;
    // The replies of a branch whose own replies the reader folded away, as a JSON list.
    tx.schema()
        .alter("thread_states", |table| {
            table.text("folded").nullable();
        })
        .await
}
