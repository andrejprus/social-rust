use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("privacy_settings", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.boolean("limited_mode").default(false);
            table.boolean("friend_list_mutual_only").default(true);
            table.boolean("tag_review").default(true);
            table.boolean("discoverable_by_email").default(false);
            table.boolean("discoverable_by_phone").default(false);
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await?;
    tx.schema()
        .create("audience_rules", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("subject_type");
            table.big_integer("subject_id").default(0);
            table.string("ability");
            table.string("audience");
            table.big_integer("group_id").default(0);
            table.boolean("shareable").default(false);
            table.timestamps();

            table.unique(["user_id", "subject_type", "subject_id", "ability"]);
            table.index(["subject_type", "subject_id", "ability", "audience"]);
            table.index(["user_id", "subject_type", "created_at"]);
        })
        .await?;
    tx.schema()
        .create("audience_member_entries", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("member_id").references("users").cascade_on_delete();
            table.string("subject_type");
            table.big_integer("subject_id").default(0);
            table.string("ability");
            table.string("effect");
            table.timestamps();

            table.unique(["user_id", "subject_type", "subject_id", "ability", "member_id"]);
            table.index(["member_id"]);
        })
        .await?;
    // Every request for a profile photo looks its owner up by the file.
    tx.schema()
        .alter("users", |table| {
            table.index(["avatar"]);
        })
        .await
}
