use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A reader's reaction to a post or a reply. Targets are of two kinds, so no foreign key
    // names them: whatever removes a post or empties a reply removes its reactions too.
    tx.schema()
        .create("reactions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // `post` or `comment`.
            table.string("target_type");
            table.big_integer("target_id");
            // The set the sign belongs to; nought is the built-in one.
            table.big_integer("set_id");
            table.string("item_key");
            // `one` where a reader has a single reaction, the sign itself where several.
            table.string("slot");
            table.timestamps();

            table.unique(["user_id", "target_type", "target_id", "slot"]);
            table.index(["target_type", "target_id", "set_id", "item_key"]);
            table.index(["user_id", "created_at"]);
        })
        .await?;
    // How one reader reacts and what they see of others.
    tx.schema()
        .create("reaction_prefs", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("preferred_key");
            // `only_me`, `friends` or `members`: who sees that the reaction is theirs.
            table.string("visible_to");
            table.boolean("show_counts");
            table.boolean("hide_until_voted");
            table.boolean("animate");
            table.boolean("vibrate");
            table.boolean("in_activity");
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await
}
