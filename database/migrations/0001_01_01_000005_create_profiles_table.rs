use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("profiles", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.unique(["user_id"]);
            table.string("handle").unique();
            table.text("bio").nullable();
            table.string("card_audience");
            table.string("bio_audience");
            table.string("birth_date_audience");
            table.string("gender_audience");
            table.timestamps();
        })
        .await
}
