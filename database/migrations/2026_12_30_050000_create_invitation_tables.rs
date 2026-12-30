use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // One invitation of one member. The code itself is never stored: it is derived from the
    // application key, the row and `code_version`, and only its hash is kept to find the row.
    tx.schema()
        .create("invitations", |table| {
            table.id();
            table.foreign_id("sender_id").references("users").cascade_on_delete();
            table.string("channel");
            table.string("recipient_email").nullable();
            table.string("domain").nullable();
            table.string("locale");
            table.text("greeting").nullable();
            // A post of the sender to open after accepting; without one, their profile.
            table.foreign_id("target_post_id").nullable().references("posts").null_on_delete();
            table.string("code_hash");
            table.integer("code_version").default(1);
            table.integer("max_uses").default(1);
            table.integer("uses").default(0);
            table.integer("valid_days");
            table.timestamp("expires_at");
            table.timestamp("revoked_at").nullable();
            // The version of the code that the invited person declined.
            table.integer("declined_version").default(0);
            // Mails asked for and mails claimed by the queue: a retried job claims nothing.
            table.integer("send_seq").default(0);
            table.integer("sent_seq").default(0);
            table.timestamp("sent_at").nullable();
            table.timestamp("reminded_at").nullable();
            table.integer("opens").default(0);
            table.timestamp("renewal_asked_at").nullable();
            table.timestamps();

            table.unique(["code_hash"]);
            table.index(["sender_id", "created_at"]);
            table.index(["recipient_email"]);
            table.index(["expires_at"]);
        })
        .await?;
    tx.schema()
        .create("invitation_uses", |table| {
            table.id();
            table.foreign_id("invitation_id").references("invitations").cascade_on_delete();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            // Whether the invited person let the sender know who they are.
            table.boolean("contact_consent").default(false);
            table.timestamps();

            table.unique(["invitation_id", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;
    // The invitation a new account came with, kept until it is answered: the address may be
    // confirmed in another browser.
    tx.schema()
        .create("invitation_claims", |table| {
            table.id();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.foreign_id("invitation_id").references("invitations").cascade_on_delete();
            table.integer("code_version");
            table.timestamps();

            table.unique(["user_id"]);
            table.index(["invitation_id"]);
        })
        .await?;
    // Addresses that asked for no more invitations, as a keyed hash of the address.
    tx.schema()
        .create("invitation_opt_outs", |table| {
            table.id();
            table.string("address_hash");
            table.timestamps();

            table.unique(["address_hash"]);
        })
        .await
}
