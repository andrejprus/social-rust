use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("email_verifications", |table| {
            table.string("locale").nullable();
            table.string("state").nullable();
            table.timestamp("claimed_until").nullable();
            table.integer("attempts").default(0);
        })
        .await
}
