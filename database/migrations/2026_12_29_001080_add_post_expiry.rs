use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            // When the post stops being shown to readers.
            table.timestamp("expires_at").nullable();
            // What the end is tied to, to end every post of it at once.
            table.string("expires_with").nullable();
            table.timestamp("expiry_warned_at").nullable();
            table.timestamp("expired_at").nullable();
            // The post a reader of an ended one is sent on to.
            table.big_integer("replacement_post_id").nullable();

            table.index(["stage", "expires_at"]);
        })
        .await
}
