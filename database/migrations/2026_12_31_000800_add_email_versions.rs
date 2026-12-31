use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The version counts the addresses an account has had, so that a letter made for an earlier
    // one stays void even if the address comes back. A null deadline means there is none.
    tx.schema()
        .alter("users", |table| {
            table.integer("email_version").default(1);
            table.timestamp("pending_until").nullable();
        })
        .await
}
