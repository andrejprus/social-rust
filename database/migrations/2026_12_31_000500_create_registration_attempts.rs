use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Which sendings of the sign-up form already ended, so that a repeat makes nothing anew.
    // No account, address or password is kept: only the waiting screen the sender was shown.
    tx.schema()
        .create("registration_attempts", |table| {
            table.id();
            table.string("guest_hash");
            table.string("attempt");
            table.string("mask");
            table.timestamp("expires_at").index();
            table.timestamps();

            table.unique(["guest_hash", "attempt"]);
        })
        .await
}
