use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("follows", |table| {
            // The place of a favourite author; zero for everybody else.
            table.integer("fave_rank").default(0);
            // How the follow was made, so that accidental ones can be taken back together.
            table.string("via").default("manual");
            table.index(["follower_id", "fave_rank"]);
        })
        .await?;
    // Sources that are no account: public topics.
    tx.schema()
        .create("feed_subscriptions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind");
            table.string("key");
            table.string("via");
            table.timestamps();

            table.unique(["user_id", "kind", "key"]);
        })
        .await?;
    // What a reader keeps out of their own feeds. The one kept out is never told.
    tx.schema()
        .create("mutes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind");
            table.string("key");
            // One feed, or `every` one of them.
            table.string("tab");
            table.timestamp("until_at").nullable();
            table.string("reason");
            table.timestamps();

            table.unique(["user_id", "kind", "key", "tab"]);
        })
        .await?;
    tx.schema()
        .create("feed_preferences", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("tab");
            table.string("open_at");
            table.boolean("remember_tab");
            table.boolean("auto_refresh");
            table.string("order_by");
            // The most of a page that favourites may take, in percent.
            table.integer("fave_share");
            table.boolean("welcome_seen");
            table.timestamp("slice_at").nullable();
            table.timestamp("last_visit_at").nullable();
            table.timestamp("previous_visit_at").nullable();
            table
                .foreign_id("last_post_id")
                .nullable()
                .references("posts")
                .null_on_delete();
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await?;
    tx.schema()
        .create("feed_reads", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.timestamp("seen_at");
            table.timestamps();

            table.unique(["user_id", "post_id"]);
            table.index(["post_id"]);
        })
        .await
}
