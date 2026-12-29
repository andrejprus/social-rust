use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("post_polls", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.string("block_key");
            table.string("mode");
            table.integer("max_choices").nullable();
            table.integer("scale_min").nullable();
            table.integer("scale_max").nullable();
            table.string("hint").nullable();
            table.timestamp("closes_at").nullable();
            table.boolean("allow_additions");
            table.boolean("hide_until_closed");
            table.integer("quorum").nullable();
            table.timestamps();

            table.unique(["post_id", "block_key"]);
        })
        .await?;

    tx.schema()
        .create("poll_options", |table| {
            table.id();
            table
                .foreign_id("poll_id")
                .references("post_polls")
                .cascade_on_delete();
            table.string("option_key");
            table.string("label");
            table.string("normalized_label");
            table.integer("position");
            table
                .foreign_id("media_asset_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("image_alt").nullable();
            // Added while the poll ran. By whom is deliberately not kept.
            table.boolean("voter_added");
            table.timestamps();

            table.unique(["poll_id", "option_key"]);
            table.unique(["poll_id", "normalized_label"]);
        })
        .await?;

    // A ballot names nobody: its key is a signature only the application can make again.
    tx.schema()
        .create("poll_ballots", |table| {
            table.id();
            table
                .foreign_id("poll_id")
                .references("post_polls")
                .cascade_on_delete();
            table.string("ballot_key");
            table.boolean("abstain");
            table.timestamps();

            table.unique(["poll_id", "ballot_key"]);
        })
        .await?;

    tx.schema()
        .create("poll_answers", |table| {
            table.id();
            table
                .foreign_id("ballot_id")
                .references("poll_ballots")
                .cascade_on_delete();
            table
                .foreign_id("option_id")
                .references("poll_options")
                .cascade_on_delete();
            table.integer("rank").nullable();
            table.integer("value").nullable();

            table.unique(["ballot_id", "option_id"]);
        })
        .await
}
