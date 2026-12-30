use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One browser session of an account, kept after it ended so that the owner can read why. It
    // is found by a random id the session holds; the framework's session id is never stored.
    tx.schema()
        .create("device_sessions", |table| {
            table.id();
            table.string("public_id");
            table.foreign_id("user_id").references("users").cascade_on_delete();
            // The device cookie of the browser, as `login_devices` keeps it.
            table.string("device");
            table.string("browser");
            table.string("os");
            table.string("region").nullable();
            table.string("ip_masked");
            table.boolean("remembered").default(false);
            // Waits for the owner to choose which older session it replaces.
            table.boolean("pending").default(false);
            table.timestamp("last_active_at");
            table.timestamp("expires_at");
            table.timestamp("revoked_at").nullable();
            table.string("revoked_reason").nullable();
            table.timestamps();

            table.unique(["public_id"]);
            table.index(["user_id", "revoked_at", "last_active_at"]);
            table.index(["user_id", "device"]);
            table.index(["revoked_at"]);
        })
        .await?;
    tx.schema()
        .alter("login_devices", |table| {
            // The last sign-in by password here, from which the absolute limit counts.
            table.timestamp("signed_in_at").nullable();
            // Set when the owner ended this browser's session: its remember cookie is refused.
            table.timestamp("remember_revoked_at").nullable();
        })
        .await
}
