use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A change of what an account is entered with, until it is finished or given up. The codes
    // are worked out from the row and are kept nowhere.
    tx.schema()
        .create("account_changes", |table| {
            table.id();
            table.string("public_id").unique();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("kind");
            table.string("stage");
            table.string("old_value");
            table.string("new_value");
            table.integer("code_version").default(1);
            table.timestamp("code_sent_at");
            // The version that left, so that a job run twice mails once.
            table.integer("sent_version").nullable();
            table.timestamp("expires_at");
            table.timestamp("old_confirmed_at").nullable();
            table.timestamp("completed_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.timestamps();

            table.index(["user_id", "stage"]);
        })
        .await
}
