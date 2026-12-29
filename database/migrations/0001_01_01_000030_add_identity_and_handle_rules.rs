use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("profiles", |table| {
            // `handle` stays the unique lowercase key; this is only how its owner spells it.
            table.string("handle_display").nullable();
            table.string("latin_name").nullable();
            table.string("pronunciation").nullable();
            table.string("name_order").nullable();
        })
        .await?;
    tx.schema()
        .alter("handle_histories", |table| {
            table.timestamp("reserved_until").nullable();
            table.timestamp("redirect_until").nullable();
        })
        .await?;
    // Outlives the account it came from, so it has no foreign key.
    tx.schema()
        .create("handle_holds", |table| {
            table.id();
            table.string("handle");
            table.timestamp("reserved_until");
            table.timestamps();

            table.index(["handle"]);
        })
        .await?;
    tx.schema()
        .create("handle_disputes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("handle");
            table.string("brand");
            table.text("details");
            table.string("status").default("open");
            table.timestamps();

            table.unique(["user_id", "handle"]);
        })
        .await
}
