use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The reader's own rules for what stays out of their feeds. Nobody else reads them.
    tx.schema()
        .create("feed_rules", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // `word`, `gallery`, `attachments` or `domain`.
            table.string("kind");
            table.text("value");
            // `hide`, or `keep` to let a post through past the rules below.
            table.string("action");
            // Where a word is looked for: `body` or `title`.
            table.string("field");
            table.boolean("case_sensitive");
            table.boolean("whole_word");
            table.boolean("include_quotes");
            table
                .foreign_id("except_author_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.date("active_until").nullable();
            table.integer("position");
            // The feeds the rule rests in, as a JSON list.
            table.string("paused_tabs");
            table.boolean("enabled");
            table.timestamps();

            table.unique(["user_id", "kind", "value", "field", "action"]);
            table.index(["user_id", "position"]);
        })
        .await
}
