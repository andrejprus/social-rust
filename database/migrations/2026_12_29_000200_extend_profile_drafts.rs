use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("profile_drafts", |table| {
            table.string("step").nullable();
            table.string("first_name").nullable();
            table.string("last_name").nullable();
            table.timestamp("privacy_reviewed_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamp("interests_chosen_at").nullable();
        })
        .await?;
    tx.schema()
        .create("user_interests", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("interest");
            table.unique(["user_id", "interest"]);
            table.timestamps();
        })
        .await
}
