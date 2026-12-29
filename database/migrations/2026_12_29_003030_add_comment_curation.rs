use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A branch may ask something, and be answered.
    tx.schema()
        .alter("comments", |table| {
            table.boolean("is_question").default(false);
            table.timestamp("resolved_at").nullable();
        })
        .await?;
    // What was said about a reply: pinned, the solution, a note. A replaced one is kept and
    // says when.
    tx.schema()
        .create("comment_marks", |table| {
            table.id();
            table.foreign_id("post_id").constrained().cascade_on_delete();
            table.foreign_id("comment_id").constrained().cascade_on_delete();
            // `pinned`, `solution`, `editorial`, `clarification` or `justification`.
            table.string("kind");
            table.string("note").nullable();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
            table.timestamp("replaced_at").nullable();
            table.timestamps();

            table.index(["post_id", "kind", "replaced_at"]);
            table.index(["comment_id", "kind"]);
        })
        .await?;
    // Two branches of one discussion that speak of the same thing.
    tx.schema()
        .create("comment_links", |table| {
            table.id();
            table.foreign_id("from_id").references("comments").cascade_on_delete();
            table.foreign_id("to_id").references("comments").cascade_on_delete();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
            table.timestamps();

            table.unique(["from_id", "to_id"]);
            table.index(["to_id"]);
        })
        .await
}
