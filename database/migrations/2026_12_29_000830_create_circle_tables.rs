use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A private list of friends. Only its owner ever learns of it.
    tx.schema()
        .create("circles", |table| {
            table.id();
            table.foreign_id("owner_id").references("users").cascade_on_delete();
            table.string("name");
            table.string("color");
            table.string("symbol");
            table.boolean("restricted").default(false);
            table.boolean("include_new_friends").default(false);
            table.boolean("pinned").default(false);
            table.timestamps();

            table.unique(["owner_id", "name"]);
        })
        .await?;
    tx.schema()
        .create("circle_members", |table| {
            table.id();
            table.foreign_id("circle_id").constrained().cascade_on_delete();
            table.foreign_id("member_id").references("users").cascade_on_delete();
            table.timestamps();

            table.unique(["circle_id", "member_id"]);
            table.index(["member_id"]);
        })
        .await?;
    // Who joined and left. One batch is one action of the owner, or one the site took itself.
    tx.schema()
        .create("circle_changes", |table| {
            table.id();
            table.foreign_id("circle_id").constrained().cascade_on_delete();
            table.foreign_id("member_id").references("users").cascade_on_delete();
            table.string("batch");
            table.string("action");
            table.boolean("automatic").default(false);
            table.boolean("reverted").default(false);
            table.timestamps();

            table.index(["circle_id", "id"]);
            table.index(["batch"]);
        })
        .await?;
    // A circle named in an audience rule.
    tx.schema()
        .create("audience_list_entries", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("list_id").references("circles").cascade_on_delete();
            table.string("subject_type");
            table.big_integer("subject_id").default(0);
            table.string("ability");
            table.string("effect");
            table.timestamps();

            table.unique(["user_id", "subject_type", "subject_id", "ability", "list_id"]);
            table.index(["list_id"]);
        })
        .await
}
