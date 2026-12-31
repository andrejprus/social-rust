use laravel::db::Transaction;

use crate::domain::legal;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Every published text of a document, kept as it was read when somebody agreed to it.
    tx.schema()
        .create("legal_revisions", |table| {
            table.id();
            table.string("document");
            table.string("revision");
            table.string("locale");
            table.text("body");
            table.string("checksum");
            table.timestamp("effective_from");
            table.timestamps();

            table.unique(["document", "revision", "locale"]);
        })
        .await?;

    legal::publish_placeholders().await
}
