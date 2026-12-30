use laravel::db::Transaction;

/// Columns that rows are looked up by and that no earlier index leads with.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("handle_histories", |table| {
            table.index(["user_id", "id"]);
        })
        .await?;
    tx.schema()
        .alter("poll_answers", |table| {
            table.index(["option_id"]);
        })
        .await?;
    tx.schema()
        .alter("post_reaction_sets", |table| {
            table.index(["set_id"]);
        })
        .await?;
    tx.schema()
        .alter("reaction_set_assignments", |table| {
            table.index(["set_id"]);
        })
        .await
}
