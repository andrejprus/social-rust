use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One browser that may be pushed to. Its address and keys are stored encrypted; the hash of
    // the address finds it again.
    tx.schema()
        .create("push_subscriptions", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("endpoint_hash");
            table.text("endpoint");
            table.text("p256dh");
            table.text("auth");
            // The device cookie of the browser, so that signing out can detach it.
            table.string("device");
            table.string("device_class");
            table.string("browser");
            table.string("vibration");
            table.timestamp("last_active_at");
            table.timestamp("last_success_at").nullable();
            table.timestamp("expired_at").nullable();
            table.timestamps();

            table.unique(["endpoint_hash"]);
            table.index(["user_id"]);
            table.index(["user_id", "device"]);
        })
        .await?;
    // The sender asks for what left lately, and for one channel's due rows.
    tx.schema()
        .alter("notification_deliveries", |table| {
            table.index(["user_id", "sent_at"]);
            table.index(["channel", "state", "available_at"]);
        })
        .await?;

    Ok(())
}
