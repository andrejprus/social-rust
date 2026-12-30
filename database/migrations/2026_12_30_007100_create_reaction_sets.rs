use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One version of a named set of signs. A published one keeps its words for good; changing
    // them makes the next version under the same key.
    tx.schema()
        .create("reaction_sets", |table| {
            table.id();
            table.string("key");
            table.integer("version");
            table.string("name");
            // The topic of the posts it is for; empty for any.
            table.string("section");
            // The kinds of post it may be given to, separated by commas.
            table.string("post_types");
            table.boolean("allows_multiple");
            table.string("neutral_key").nullable();
            // Empty while the set is being made.
            table.timestamp("published_at").nullable();
            // Set once no sign may be added any more.
            table.timestamp("closed_at").nullable();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["key", "version"]);
        })
        .await?;
    tx.schema()
        .create("reaction_items", |table| {
            table.id();
            table.foreign_id("set_id").references("reaction_sets").cascade_on_delete();
            table.string("key");
            table.string("label");
            // On the private media disk. Versions of a set share the file.
            table.string("image_path");
            table.string("image_hash");
            // What the check of the picture found worth saying, separated by commas.
            table.string("warnings");
            table.integer("position");
            table.integer("quick_position").nullable();
            table.timestamp("retired_at").nullable();
            table.timestamps();

            table.unique(["set_id", "key"]);
            table.unique(["set_id", "image_hash"]);
        })
        .await?;
    // Which set posts of one kind and topic are offered. Without an end it is what new posts
    // keep; with one it only changes the picker between the two times.
    tx.schema()
        .create("reaction_set_assignments", |table| {
            table.id();
            table.foreign_id("set_id").references("reaction_sets").cascade_on_delete();
            table.string("section");
            table.string("post_type");
            table.timestamp("starts_at");
            table.timestamp("ends_at").nullable();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
            table.timestamps();

            table.index(["post_type", "section", "starts_at"]);
        })
        .await?;
    // The set a post was published with. A post without a row keeps the built-in signs.
    tx.schema()
        .create("post_reaction_sets", |table| {
            table.id();
            table.foreign_id("post_id").references("posts").cascade_on_delete();
            table.foreign_id("set_id").references("reaction_sets").cascade_on_delete();
            table.timestamps();

            table.unique(["post_id"]);
        })
        .await
}
