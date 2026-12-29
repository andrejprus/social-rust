use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A feed the reader puts together: its sources, its conditions and how it is reached.
    tx.schema()
        .create("feed_sets", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("description");
            table.string("cover");
            // Every topic a group names is asked for, not any one of them.
            table.boolean("match_all");
            // How many days back it reaches from now; nought has no end.
            table.integer("window_days");
            // Set while its composition can be copied by link.
            table.string("share_token").nullable();
            // The set it was copied from, and how far its changes were taken over.
            table
                .foreign_id("forked_from_id")
                .nullable()
                .references("feed_sets")
                .null_on_delete();
            table.boolean("follow_updates");
            table.boolean("inherit_criteria");
            table.big_integer("origin_revision");
            // Counts the changes of what it is made of.
            table.big_integer("revision").default(0);
            table.integer("hotkey").nullable();
            table.integer("position");
            // A tab of the home screen, and the one it opens on.
            table.boolean("on_home").default(false);
            table.boolean("starts_home").default(false);
            table.date("hidden_until").nullable();
            table.timestamp("last_opened_at").nullable();
            table.timestamps();

            table.unique(["share_token"]);
            table.index(["user_id", "position"]);
        })
        .await?;
    tx.schema()
        .create("feed_set_sources", |table| {
            table.id();
            table.foreign_id("feed_set_id").constrained().cascade_on_delete();
            // `author`, `topic` or `set`.
            table.string("kind");
            table.string("key");
            // Left out when the composition is shared.
            table.boolean("private").default(false);
            // Came with a copy; taken off by its new owner it stays off.
            table.boolean("inherited").default(false);
            table.boolean("dropped").default(false);
            table.timestamps();

            table.unique(["feed_set_id", "kind", "key"]);
        })
        .await?;
    tx.schema()
        .create("feed_set_criteria", |table| {
            table.id();
            table.foreign_id("feed_set_id").constrained().cascade_on_delete();
            // Conditions of one group hold together; any group is enough.
            table.integer("group_no");
            table.string("field");
            table.string("value");
            table.boolean("inherited").default(false);
            table.boolean("dropped").default(false);
            table.timestamps();

            table.unique(["feed_set_id", "group_no", "field", "value"]);
        })
        .await
}
