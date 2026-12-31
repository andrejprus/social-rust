use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One row for each confirmation letter: whom and which address it was made for, when its
    // link stops working and how its delivery went. No link is stored.
    tx.schema()
        .create("verification_issues", |table| {
            table.id();
            table.string("public_id");
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.integer("email_version");
            // A keyed digest of the address the letter goes to.
            table.string("email_mark");
            // The command that asked for the letter, so that repeating it makes no second one.
            table.string("request_key");
            table.timestamp("requested_at");
            // Fixed when a worker first prepares the letter.
            table.timestamp("issued_at").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.string("revoked_reason").nullable();
            // Set on the letter that confirmed the address.
            table.timestamp("used_at").nullable();
            table.string("locale").nullable();
            table.string("state");
            table.timestamp("claimed_until").nullable();
            table.integer("attempts").default(0);
            table.timestamp("queued_at").nullable();
            table.timestamp("delivered_at").nullable();
            table.string("provider_id").nullable();
            table.timestamp("failed_at").nullable();
            table.string("failure").nullable();
            table.timestamps();

            table.unique(["public_id"]);
            table.unique(["request_key"]);
            table.index(["user_id", "requested_at"]);
            table.index(["state", "queued_at"]);
        })
        .await?;
    tx.schema()
        .create("verification_attempts", |table| {
            table.id();
            table.foreign_id("issue_id").references("verification_issues").cascade_on_delete();
            table.integer("number");
            table.string("category");
            table.integer("code").nullable();
            table.timestamp("attempted_at");
            table.timestamp("recorded_at");
            table.timestamp("retry_at").nullable();
            table.timestamps();

            table.unique(["issue_id", "number"]);
        })
        .await?;
    // What happened to an account, noted in the transaction that made it happen and told to the
    // rest of the application after it.
    tx.schema()
        .create("account_events", |table| {
            table.id();
            table.string("event_id");
            table.string("kind");
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.integer("email_version");
            table.timestamp("occurred_at");
            table.timestamp("published_at").nullable();
            table.timestamps();

            table.unique(["event_id"]);
            table.unique(["kind", "user_id", "email_version"]);
            table.index(["published_at", "occurred_at"]);
        })
        .await
}
