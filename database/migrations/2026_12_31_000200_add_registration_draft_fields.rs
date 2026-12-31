use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // What registration was told, for the questionnaire it starts.
    tx.schema()
        .alter("profile_drafts", |table| {
            table.date("birth_date").nullable();
            table.string("locale").nullable();
            table.string("gender").nullable();
        })
        .await
}
