use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.string("public_id");
            table.foreign_id("author_id").references("users").cascade_on_delete();
            // One per composer: a repeated submission finds the post instead of making another.
            table.string("client_id");
            table.string("stage");
            table.big_integer("version").default(1);
            // Stored text, so that a value this version does not know lets nobody in.
            table.string("audience");
            table.string("comment_audience");
            table.string("language").default("en");
            table.text("plain_text");
            table.string("format").default("text");
            table.big_integer("current_revision_id").nullable();
            table.boolean("allow_embed").default(false);
            table.boolean("allow_reposts").default(false);
            table.boolean("indexable").default(false);
            table.boolean("in_catalog").default(false);
            table.timestamp("published_at").nullable();
            table.timestamp("announce_at").nullable();
            table.timestamps();

            table.unique(["public_id"]);
            table.unique(["author_id", "client_id"]);
            table.index(["author_id", "stage", "updated_at"]);
            table.index(["author_id", "published_at", "id"]);
            table.index(["stage", "published_at", "id"]);
        })
        .await?;
    tx.schema()
        .create("post_revisions", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.big_integer("number");
            table.foreign_id("editor_id").references("users").cascade_on_delete();
            table.string("kind");
            table.text("blocks");
            table.text("plain_text");
            table.timestamps();

            table.unique(["post_id", "number"]);
        })
        .await?;
    tx.schema()
        .create("media_assets", |table| {
            table.id();
            table.string("public_id");
            table.foreign_id("owner_id").references("users").cascade_on_delete();
            table.string("path");
            table.string("mime");
            table.big_integer("width");
            table.big_integer("height");
            table.big_integer("bytes");
            table.string("status");
            table.timestamps();

            table.unique(["public_id"]);
            table.index(["owner_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("post_attachments", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("media_asset_id").constrained().cascade_on_delete();
            table.string("block_key");
            table.big_integer("position").default(0);
            table.string("alt");
            table.string("caption").nullable();
            table.timestamps();

            table.unique(["post_id", "media_asset_id"]);
            table.index(["media_asset_id"]);
        })
        .await?;
    tx.schema()
        .create("post_topics", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.string("topic");

            table.unique(["post_id", "topic"]);
            table.index(["topic"]);
        })
        .await?;
    // People and circles named by one post, let in or kept out.
    tx.schema()
        .create("post_audience_members", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("rule");

            table.unique(["post_id", "user_id", "rule"]);
            table.index(["user_id", "rule"]);
        })
        .await?;
    tx.schema()
        .create("post_audience_lists", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("circle_id").constrained().cascade_on_delete();
            table.string("rule");

            table.unique(["post_id", "circle_id", "rule"]);
            table.index(["circle_id"]);
        })
        .await?;
    tx.schema()
        .create("post_audience_changes", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("actor_id").references("users").cascade_on_delete();
            table.text("previous");
            table.text("current");
            table.timestamps();

            table.index(["post_id", "id"]);
        })
        .await?;
    // Only the hash of a link's token is kept.
    tx.schema()
        .create("post_share_links", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.string("token_hash");
            table.timestamp("expires_at");
            table.timestamp("revoked_at").nullable();
            table.timestamps();

            table.unique(["token_hash"]);
            table.index(["post_id", "id"]);
        })
        .await?;
    tx.schema()
        .create("privacy_bulk_changes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("audience");
            table.timestamp("before_at");
            table.big_integer("max_post_id");
            table.big_integer("cursor").default(0);
            table.big_integer("matched").default(0);
            table.big_integer("changed").default(0);
            table.string("status");
            table.timestamps();

            table.index(["user_id", "status"]);
        })
        .await
}
