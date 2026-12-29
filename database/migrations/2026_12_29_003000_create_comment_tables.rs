use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Replies under a post. A deleted one stays as an empty row, so that what was said under it
    // keeps its place; only the post takes its replies with it.
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("comments");
            // The first reply of its branch, itself for one at the root.
            table.foreign_id("root_id").nullable().references("comments");
            table.integer("depth");
            table.foreign_id("author_id").nullable().references("users").null_on_delete();
            // The composer's own key: sending the same one twice stores one reply.
            table.string("client_token");
            table.text("body");
            table.big_integer("body_version").default(1);
            // `thread`, or `post_author` for a branch only the post author and `private_to_id` read.
            table.string("visibility");
            table
                .foreign_id("private_to_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.boolean("anonymous");
            table.timestamp("edited_at").nullable();
            table.timestamp("deleted_at").nullable();
            table.string("correction_note").nullable();
            // A quote of the post, or of the reply named here; the words as they were quoted.
            table.big_integer("quote_source_id").nullable();
            table.text("quote_text").nullable();
            table.string("image_path").nullable();
            table.integer("image_width").nullable();
            table.integer("image_height").nullable();
            table.string("image_alt").nullable();
            table.timestamps();

            table.unique(["author_id", "client_token"]);
            table.index(["post_id", "id"]);
            table.index(["root_id", "id"]);
            table.index(["parent_id"]);
            table.index(["author_id", "id"]);
            table.index(["private_to_id"]);
            table.index(["quote_source_id"]);
        })
        .await?;
    tx.schema()
        .create("comment_addressees", |table| {
            table.id();
            table.foreign_id("comment_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // `reply_to` or `mention`.
            table.string("kind");
            table.timestamps();

            table.unique(["comment_id", "user_id"]);
            table.index(["user_id", "comment_id"]);
        })
        .await?;
    // One row per reply a reader has had in front of them, with the version they saw.
    tx.schema()
        .create("comment_reads", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("comment_id").constrained().cascade_on_delete();
            table.big_integer("seen_version");
            table.timestamp("seen_at");
            table.timestamps();

            table.unique(["user_id", "comment_id"]);
        })
        .await?;
    tx.schema()
        .create("thread_states", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table
                .foreign_id("root_id")
                .references("comments")
                .cascade_on_delete();
            // `auto`, `open` or `closed`, as the reader left the branch.
            table.string("view");
            // The last reply of the branch they looked at.
            table.big_integer("position_comment_id");
            table.timestamps();

            table.unique(["user_id", "root_id"]);
        })
        .await
}
