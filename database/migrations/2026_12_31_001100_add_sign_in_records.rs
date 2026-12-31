use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One row for each completed sign-in, written in the transaction that let it in. The attempt
    // it came from is unique, so that one sending of a form lets in once. It holds neither what
    // was typed nor an address.
    tx.schema()
        .create("login_events", |table| {
            table.id();
            table.string("attempt_id");
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.timestamp("completed_at");
            table.string("kind");
            table.string("scope");
            table.string("identifier_kind").nullable();
            // Not a foreign key: the history stays when a browser is forgotten.
            table.big_integer("login_device_id").nullable();
            table.big_integer("series_mark").nullable();
            table.timestamps();

            table.unique(["attempt_id"]);
            table.index(["user_id", "completed_at", "id"]);
        })
        .await?;
    tx.schema()
        .alter("login_devices", |table| {
            table.big_integer("first_login_event_id").nullable();
            table.timestamp("last_seen_at").nullable();
        })
        .await?;
    // Null on sessions from before: their scope follows the address, and no event made them.
    tx.schema()
        .alter("device_sessions", |table| {
            table.big_integer("login_event_id").nullable();
            table.string("scope").nullable();
            table.integer("security_version").default(0);
        })
        .await?;
    // Raised when an account is barred or let back in, so that what was given out before is
    // checked again.
    tx.schema()
        .alter("users", |table| {
            table.integer("security_version").default(0);
        })
        .await
}
