use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The consent asked of each writer before their branch becomes a post of its own.
    tx.schema()
        .create("promotion_requests", |table| {
            table.id();
            table.foreign_id("root_id").references("comments").cascade_on_delete();
            table.foreign_id("participant_id").references("users").cascade_on_delete();
            table.foreign_id("requested_by").nullable().references("users").null_on_delete();
            // `pending`, `accepted` or `declined`.
            table.string("status");
            // The replies and their versions the answer is about.
            table.text("words");
            table.foreign_id("new_post_id").nullable().references("posts").null_on_delete();
            table.timestamps();

            table.unique(["root_id", "participant_id"]);
            table.index(["participant_id", "status"]);
        })
        .await
}
