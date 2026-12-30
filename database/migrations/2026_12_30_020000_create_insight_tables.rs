use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One view or link press. The id is made by the browser and kept over retries, so a
    // delivery that arrives twice is stored once. No reader id means a signed-out guest.
    tx.schema()
        .create("view_events", |table| {
            table.id();
            table.string("event_id");
            table.foreign_id("post_id").references("posts").cascade_on_delete();
            table
                .foreign_id("reader_id")
                .nullable()
                .references("users")
                .cascade_on_delete();
            table.string("kind");
            table.string("source");
            // As it stood when the post was seen.
            table.boolean("follower").default(false);
            table.boolean("repeat").default(false);
            table.boolean("after_end").default(false);
            table.big_integer("revision_id").nullable();
            // The calendar day in UTC.
            table.string("day");
            table.timestamp("occurred_at");
            table.boolean("counted").default(false);

            table.unique(["event_id"]);
            table.index(["post_id", "day"]);
            table.index(["reader_id", "post_id"]);
            table.index(["counted"]);
            table.index(["day"]);
        })
        .await?;
    // What one post reached on one day, per source and in all, worked out from the events.
    tx.schema()
        .create("daily_reach", |table| {
            table.id();
            table.foreign_id("post_id").references("posts").cascade_on_delete();
            table.string("day");
            table.string("source");
            table.big_integer("impressions").default(0);
            table.big_integer("repeats").default(0);
            table.big_integer("opens").default(0);
            table.big_integer("readers").default(0);
            table.big_integer("guests").default(0);
            table.big_integer("outside").default(0);
            table.boolean("complete").default(false);
            // The readers when the day was closed, and when late data changed them since.
            table.big_integer("closed_readers").nullable();
            table.timestamp("revised_at").nullable();
            table.timestamps();

            table.unique(["post_id", "day", "source"]);
            table.index(["complete", "day"]);
        })
        .await?;
    // How far one visit of a post got. Repeated reports of a visit only ever raise it.
    tx.schema()
        .create("reading_sessions", |table| {
            table.id();
            table.string("session_id");
            table.foreign_id("post_id").references("posts").cascade_on_delete();
            table
                .foreign_id("reader_id")
                .nullable()
                .references("users")
                .cascade_on_delete();
            table.string("day");
            table.string("source");
            table.string("mode");
            table.big_integer("active_ms").default(0);
            table.big_integer("blocks").default(0);
            table.big_integer("deepest").default(0);
            table.boolean("middle").default(false);
            table.boolean("finished").default(false);
            table.boolean("jumped").default(false);
            table.big_integer("first_heading_ms").nullable();
            // How often each chapter was gone back to, as a JSON map.
            table.text("returns");
            table.timestamps();

            table.unique(["session_id"]);
            table.index(["post_id", "day"]);
            table.index(["reader_id", "post_id"]);
            table.index(["day"]);
        })
        .await?;

    Ok(())
}
