use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // What one account chose about being seen online. That it is online is never stored here.
    tx.schema()
        .create("presence_settings", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("audience").default("only_me");
            // A status set by hand, its reason and until when it holds.
            table.string("manual").nullable();
            table.string("manual_reason").nullable();
            table.timestamp("manual_until").nullable();
            // Hours in which the owner is ready to answer, in their own time zone. Days are
            // bits, Monday first; times are minutes from midnight.
            table.boolean("schedule_enabled").default(false);
            table.integer("schedule_days").default(31);
            table.integer("schedule_from").default(540);
            table.integer("schedule_to").default(1080);
            table.string("timezone").default("UTC");
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await?;
    // People who are never shown the owner's status, whatever the audience says.
    tx.schema()
        .create("presence_exclusions", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.foreign_id("excluded_id").references("users").cascade_on_delete();
            table.timestamps();

            table.unique(["user_id", "excluded_id"]);
            table.index(["excluded_id"]);
        })
        .await?;
    tx.schema()
        .alter("login_devices", |table| {
            // Activity in this browser never counts towards the owner's status.
            table.boolean("presence_hidden").default(false);
        })
        .await
}
