use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // What a reader's rules say of one post, worked out once: the rule that keeps it out of
    // each feed, or nothing. The digest names the rules and blocks it was worked out under.
    tx.schema()
        .create("feed_verdicts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.string("digest");
            table.big_integer("all_rule").nullable();
            table.big_integer("following_rule").nullable();
            table.big_integer("close_rule").nullable();
            table.big_integer("faves_rule").nullable();
            table.big_integer("set_rule").nullable();
            table.timestamps();

            table.unique(["user_id", "post_id"]);
            table.index(["post_id"]);
        })
        .await
}
