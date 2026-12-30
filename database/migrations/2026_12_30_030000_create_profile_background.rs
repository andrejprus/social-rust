use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Each kind of detail has an audience of its own, closed until the owner opens it.
    tx.schema()
        .alter("profiles", |table| {
            table.string("city_audience").default("only_me");
            table.string("education_audience").default("only_me");
            table.string("work_audience").default("only_me");
            table.string("profession_audience").default("only_me");
            table.string("languages_audience").default("only_me");
            table.string("interests_audience").default("only_me");
            table.string("profession").nullable();
            table.string("profession_key").nullable();
            table.boolean("suggest_by_profession").default(true);
        })
        .await?;
    // The `_key` columns hold the same words folded for searching.
    tx.schema()
        .create("residences", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("country").nullable();
            table.string("region").nullable();
            table.string("region_key").nullable();
            table.string("city");
            table.string("city_key");
            table.integer("from_year").nullable();
            table.integer("to_year").nullable();
            table.timestamps();

            table.index(["user_id"]);
            table.index(["city_key"]);
        })
        .await?;
    tx.schema()
        .create("study_periods", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // `school` or `university`.
            table.string("stage");
            table.string("institution");
            table.string("institution_key");
            table.string("faculty").nullable();
            table.string("faculty_key").nullable();
            table.integer("from_year").nullable();
            table.integer("to_year").nullable();
            table.timestamps();

            table.index(["user_id"]);
            table.index(["institution_key"]);
        })
        .await?;
    tx.schema()
        .create("employments", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("organization");
            table.string("organization_key");
            table.string("title").nullable();
            table.integer("from_year").nullable();
            // Empty while the work goes on.
            table.integer("to_year").nullable();
            table.timestamps();

            table.index(["user_id"]);
            table.index(["organization_key"]);
        })
        .await?;
    tx.schema()
        .create("user_languages", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("code");
            table.boolean("native").default(false);
            table.timestamps();

            table.unique(["user_id", "code"]);
            table.index(["code", "native"]);
        })
        .await
}
