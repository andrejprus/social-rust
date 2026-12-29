use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_verifications", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("email");
            table.string("nonce");
            table.timestamp("sent_at").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamp("failed_at").nullable();
            table.string("failure").nullable();
            table.timestamp("registered_at").nullable();
            table.timestamp("first_verified_at").nullable();
            table.timestamps();

            table.index(["registered_at", "first_verified_at"]);
        })
        .await
}
