use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // What the author of a post decided about the replies under it. A post without a row
    // takes replies from whoever may comment, at any time.
    tx.schema()
        .create("comment_settings", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.timestamp("replies_open_at").nullable();
            table.timestamp("replies_close_at").nullable();
            table.string("closing_note").nullable();
            // `everyone` who may comment, or only those the post names.
            table.string("reply_policy");
            // The first reply of a branch that stays open past the closing time.
            table.big_integer("open_root_id").nullable();
            // A reader may give several reactions to the post and its replies.
            table.boolean("multiple_reactions");
            table.timestamps();

            table.unique(["post_id"]);
        })
        .await
}
