use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            // The draft a branch was forked from, and what the branch is for.
            table.big_integer("forked_from_id").nullable();
            table.string("branch_purpose").nullable();
            table.big_integer("readiness").default(0);
            table.timestamp("edited_at").nullable();
            table.string("edit_note").nullable();
            table.boolean("history_public").default(false);
            table.timestamp("pinned_at").nullable();
            table.timestamp("pinned_until").nullable();
            table.big_integer("pin_position").nullable();
            table.timestamp("archived_at").nullable();
            table.timestamp("trashed_at").nullable();
            // The stage a deleted post goes back to when the deletion is undone.
            table.string("trashed_from").nullable();
            table.timestamp("purge_after").nullable();
            // Who could read it when it was put aside, to ask again if that changed.
            table.string("set_aside_audience").nullable();

            table.index(["forked_from_id"]);
            table.index(["stage", "purge_after"]);
        })
        .await?;
    tx.schema()
        .alter("post_revisions", |table| {
            // The post's version when this was stored: what a later save is merged from.
            table.big_integer("post_version").default(0);
            table.string("checkpoint_name").nullable();
            table.string("note").nullable();
            table.string("edit_kind").nullable();
        })
        .await
}
