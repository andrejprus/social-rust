use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("first_name");
            table.string("last_name");
            table.string("name");
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.date("birth_date").nullable();
            table.string("gender").nullable();
            table.string("avatar").nullable();
            table.text("two_factor").nullable();
            table.remember_token();
            table.timestamps();
        })
        .await
}
