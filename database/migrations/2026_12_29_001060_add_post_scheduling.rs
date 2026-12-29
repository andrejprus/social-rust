use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            table.timestamp("scheduled_at").nullable();
            table.string("scheduled_zone").nullable();
            table.string("schedule_problem").nullable();

            table.index(["stage", "scheduled_at"]);
        })
        .await?;
    tx.schema()
        .create("post_publish_runs", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.timestamp("scheduled_at");
            table.string("status");
            table.big_integer("attempts").default(0);
            table.timestamp("next_try_at").nullable();
            table.string("last_error").nullable();
            table.timestamps();

            table.unique(["post_id", "scheduled_at"]);
            table.index(["status", "next_try_at"]);
        })
        .await?;
    tx.schema()
        .create("post_queue_pauses", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await
}
