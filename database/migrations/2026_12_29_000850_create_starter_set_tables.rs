use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Authors somebody recommends together, open to every member.
    tx.schema()
        .create("starter_sets", |table| {
            table.id();
            table.foreign_id("curator_id").references("users").cascade_on_delete();
            table.string("name");
            table.string("description");
            table.timestamps();

            table.unique(["curator_id", "name"]);
        })
        .await?;
    tx.schema()
        .create("starter_set_authors", |table| {
            table.id();
            table.foreign_id("starter_set_id").constrained().cascade_on_delete();
            table.foreign_id("author_id").references("users").cascade_on_delete();
            table.timestamps();

            table.unique(["starter_set_id", "author_id"]);
            table.index(["author_id"]);
        })
        .await
}
