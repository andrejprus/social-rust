use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One direction each: following somebody says nothing about the way back.
    tx.schema()
        .create("follows", |table| {
            table.id();
            table.foreign_id("follower_id").references("users").cascade_on_delete();
            table.foreign_id("followed_id").references("users").cascade_on_delete();
            table.string("status");
            table.boolean("by_friendship").default(false);
            table.timestamp("started_at").nullable();
            table.boolean("paused").default(false);
            table.date("paused_until").nullable();
            table.boolean("hide_reposts").default(false);
            table.boolean("originals_only").default(false);
            table.text("topics");
            table.timestamp("cooldown_until").nullable();
            table.timestamps();

            table.unique(["follower_id", "followed_id"]);
            table.index(["followed_id", "status", "id"]);
            table.index(["follower_id", "status", "started_at"]);
        })
        .await?;
    tx.schema()
        .alter("friend_settings", |table| {
            table.string("follow_policy").default("approval");
            table.boolean("friends_may_follow").default(false);
            table.boolean("follow_invites").default(false);
        })
        .await
}
