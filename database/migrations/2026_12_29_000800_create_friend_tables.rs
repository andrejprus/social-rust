use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One row per pair, the smaller id first. `constrained()` would infer the wrong tables.
    tx.schema()
        .create("friendships", |table| {
            table.id();
            table.foreign_id("min_user_id").references("users").cascade_on_delete();
            table.foreign_id("max_user_id").references("users").cascade_on_delete();
            table.string("source");
            table.timestamps();

            table.unique(["min_user_id", "max_user_id"]);
            table.index(["max_user_id"]);
        })
        .await?;

    // One row per pair as well, reused by whoever asks next.
    tx.schema()
        .create("friend_requests", |table| {
            table.id();
            table.foreign_id("min_user_id").references("users").cascade_on_delete();
            table.foreign_id("max_user_id").references("users").cascade_on_delete();
            table.foreign_id("requester_id").references("users").cascade_on_delete();
            table.foreign_id("recipient_id").references("users").cascade_on_delete();
            table.string("status");
            table.text("intro").nullable();
            table.timestamp("sent_at");
            table.timestamp("expires_at");
            table.timestamp("decided_at").nullable();
            table.date("snoozed_until").nullable();
            table.timestamp("cooldown_until").nullable();
            table.timestamps();

            table.unique(["min_user_id", "max_user_id"]);
            table.index(["recipient_id", "status", "sent_at"]);
            table.index(["requester_id", "status", "sent_at"]);
        })
        .await?;

    tx.schema()
        .create("friend_settings", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("who_can_request");
            table.boolean("requests_paused").default(false);
            table.boolean("contact_sharing").default(false);
            table.timestamps();
        })
        .await?;

    // What one person privately keeps about another; never shown to anyone else.
    tx.schema()
        .create("relationship_prefs", |table| {
            table.id();
            table.foreign_id("owner_id").references("users").cascade_on_delete();
            table.foreign_id("other_id").references("users").cascade_on_delete();
            table.string("alias").nullable();
            table.text("note").nullable();
            table.boolean("pinned").default(false);
            table.boolean("posts_muted").default(false);
            table.date("remind_on").nullable();
            table.boolean("hide_anniversary").default(false);
            table.boolean("refuses_requests").default(false);
            table.boolean("hide_suggestion").default(false);
            table.timestamps();

            table.unique(["owner_id", "other_id"]);
            table.index(["other_id"]);
        })
        .await
}
