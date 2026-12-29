use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("status").default("pending_email");
            table.boolean("newsletter").default(false);
        })
        .await
}
