use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("post_coauthors", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("status");
            // What the post looked like when it was approved: a later change asks again.
            table.string("approved_mark").nullable();
            table.timestamps();

            table.unique(["post_id", "user_id"]);
            table.index(["user_id", "status"]);
        })
        .await
}
