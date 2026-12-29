use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_blocks", |table| {
            table.id();
            // `constrained()` would infer the wrong table from these names.
            table.foreign_id("blocker_id").references("users").cascade_on_delete();
            table.foreign_id("blocked_id").references("users").cascade_on_delete();
            table.string("mode");
            // The other person as they were shown then; the list never reads them again.
            table.string("label");
            table.text("reason").nullable();
            table.timestamp("started_at");
            table.timestamp("expires_at").nullable();
            table.timestamp("lifted_at").nullable();
            table.timestamp("request_pause_until").nullable();
            table.big_integer("version").default(1);
            table.timestamps();

            table.unique(["blocker_id", "blocked_id"]);
            table.index(["blocked_id"]);
            table.index(["blocker_id", "mode", "started_at"]);
        })
        .await
}
