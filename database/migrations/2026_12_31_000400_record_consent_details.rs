use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Empty for agreements given before they were recorded in this much detail.
    tx.schema()
        .alter("consent_records", |table| {
            table.string("locale").nullable();
            table.string("channel").nullable();
            table.timestamp("accepted_at").nullable();
            table.unique(["user_id", "document", "version", "channel"]);
        })
        .await?;

    // News asked for at registration, not yet a subscription.
    tx.schema()
        .create("newsletter_requests", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("offer");
            table.string("source");
            table.timestamp("requested_at");
            table.timestamp("confirmed_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.timestamps();

            table.unique(["user_id", "offer"]);
        })
        .await
}
