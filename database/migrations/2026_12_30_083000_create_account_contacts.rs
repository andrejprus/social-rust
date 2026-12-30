use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Further ways an owner can be reached. None of them ever signs in.
    tx.schema()
        .create("account_contacts", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("kind");
            table.string("value");
            table.timestamp("verified_at").nullable();
            table.integer("code_version").default(1);
            table.timestamp("code_sent_at").nullable();
            // The version that left, so that a job run twice mails once.
            table.integer("sent_version").nullable();
            // Set when the mailbox refused a mail for good, until it is proved again.
            table.timestamp("bounced_at").nullable();
            table.timestamps();

            table.unique(["user_id", "kind", "value"]);
            table.index(["kind", "value"]);
        })
        .await
}
