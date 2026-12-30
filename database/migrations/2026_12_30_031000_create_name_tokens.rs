use laravel::db::{self, Transaction};

use crate::domain::discovery::index;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The folded words of every name, so that people are found without scanning accounts.
    tx.schema()
        .create("name_tokens", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("token");
            // `name` for the name shown, `latin` for the spelling limited mode keeps back.
            table.string("source");

            table.index(["token", "user_id"]);
            table.index(["user_id"]);
        })
        .await?;
    // Those who already have a profile can be found at once.
    let profiled: Vec<u64> = db::table("profiles").pluck("user_id").await?;
    for user in profiled {
        index::refresh(user).await?;
    }

    Ok(())
}
