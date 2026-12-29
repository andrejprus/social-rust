use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("posts", |table| {
            // The address the post's card shows, the one thing it is about.
            table.string("canonical_url").nullable();
            table.index(["canonical_url"]);
        })
        .await?;
    tx.schema()
        .create("link_cards", |table| {
            table.id();
            table.string("url_key").unique();
            table.text("url");
            table.text("final_url").nullable();
            table.string("domain");
            table.string("title").nullable();
            table.text("description").nullable();
            table.string("publisher").nullable();
            table.string("lang").nullable();
            table.string("icon_path").nullable();
            table.string("image_path").nullable();
            table.string("status");
            table.timestamp("fetched_at").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("post_link_cards", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("link_card_id").constrained().cascade_on_delete();
            // What the author wrote; it wins over what the page says and is this post's own.
            table.string("title").nullable();
            table.text("description").nullable();
            table.boolean("enabled");
            table.string("variant");
            table.string("position");
            table.string("cover_path").nullable();
            table.string("cover_alt").nullable();
            table.timestamps();

            table.unique(["post_id"]);
        })
        .await
}
