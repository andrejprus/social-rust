use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("password_resets", |table| {
            table.id();
            table.string("public_id").unique();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.timestamp("expires_at");
            table.timestamp("sent_at").nullable();
            table.timestamp("used_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.timestamps();

            table.index(["user_id"]);
        })
        .await?;
    tx.schema()
        .create("recovery_requests", |table| {
            table.id();
            table.string("account_email");
            table.string("contact_email");
            table.text("details");
            table.timestamps();

            table.index(["account_email"]);
        })
        .await
}
