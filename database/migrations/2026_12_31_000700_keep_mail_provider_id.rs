use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("email_verifications", |table| {
            table.string("provider_id").nullable();
        })
        .await
}
