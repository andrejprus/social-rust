use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One event as one person is told of it. No words of its source are kept: they are read
    // again, with the reader's rights, every time.
    tx.schema()
        .create("notifications", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            // The same event told again finds its row, also after the reader deleted it.
            table.string("event_key");
            table.string("kind");
            table.string("topic");
            table.integer("priority");
            table.boolean("direct");
            // Which rule let it through.
            table.string("reason");
            // Whether the reader wants it in the list, or only through another channel.
            table.boolean("listed");
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("source_type");
            table.integer("source_id");
            table.string("group_key");
            table.timestamp("occurred_at");
            table.timestamp("seen_at").nullable();
            table.timestamp("read_at").nullable();
            table.timestamp("snoozed_until").nullable();
            table.timestamp("pinned_at").nullable();
            table.timestamp("deleted_at").nullable();
            table.timestamp("deadline_at").nullable();
            table.timestamps();

            table.unique(["user_id", "event_key"]);
            table.index(["user_id", "read_at", "id"]);
            table.index(["user_id", "occurred_at", "id"]);
            table.index(["user_id", "group_key"]);
            table.index(["source_type", "source_id"]);
        })
        .await?;
    // One sending of an event over a channel. It holds no words and no address.
    tx.schema()
        .create("notification_deliveries", |table| {
            table.id();
            table.foreign_id("notification_id").references("notifications").cascade_on_delete();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("channel");
            table.string("target");
            table.string("state");
            table.integer("priority");
            table.timestamp("available_at");
            table.integer("attempts");
            table.string("error_kind").nullable();
            table.string("last_error").nullable();
            table.string("provider_id").nullable();
            table.string("receipt");
            table.timestamp("queued_at").nullable();
            table.timestamp("sent_at").nullable();
            table.timestamp("confirmed_at").nullable();
            table.timestamp("cancelled_at").nullable();
            table.timestamps();

            table.unique(["notification_id", "channel", "target"]);
            table.unique(["receipt"]);
            table.index(["state", "available_at", "priority"]);
            table.index(["user_id", "created_at"]);
        })
        .await?;
    // Times of day are minutes after midnight in the reader's own zone.
    tx.schema()
        .create("notification_settings", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("preset");
            table.string("reply_scope");
            table.string("priority_circle");
            table.integer("hourly_limit");
            table.string("timezone");
            table.boolean("quiet_enabled");
            table.integer("quiet_start");
            table.integer("quiet_end");
            table.integer("weekend_quiet_start");
            table.integer("weekend_quiet_end");
            table.boolean("work_enabled");
            table.integer("work_start");
            table.integer("work_end");
            table.integer("work_quiet_start");
            table.integer("work_quiet_end");
            table.boolean("close_bypasses_quiet");
            table.boolean("active_only");
            table.date("vacation_until").nullable();
            table.timestamp("noise_dismissed_at").nullable();
            table.timestamps();

            table.unique(["user_id"]);
        })
        .await?;
    // A topic the reader set by hand; the others follow the preset.
    tx.schema()
        .create("notification_preferences", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("topic");
            table.boolean("in_app");
            table.boolean("email");
            table.boolean("push_desktop");
            table.boolean("push_mobile");
            table.timestamps();

            table.unique(["user_id", "topic"]);
        })
        .await?;
    tx.schema()
        .create("alert_rules", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("scope");
            table.string("target");
            table.string("effect");
            table.timestamps();

            table.unique(["user_id", "scope", "target"]);
        })
        .await?;
    // People the reader counts as work. The close circle is the pinned friends.
    tx.schema()
        .create("alert_contacts", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.foreign_id("contact_id").references("users").cascade_on_delete();
            table.string("circle");
            table.timestamps();

            table.unique(["user_id", "contact_id"]);
        })
        .await?;

    Ok(())
}
