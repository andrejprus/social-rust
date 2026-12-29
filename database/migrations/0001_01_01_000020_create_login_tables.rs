use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.timestamp("last_login_at").nullable();
            table.timestamp("frozen_until").nullable();
        })
        .await?;
    tx.schema()
        .create("login_devices", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("device");
            table.string("user_agent").nullable();
            table.timestamps();

            table.unique(["user_id", "device"]);
        })
        .await?;
    tx.schema()
        .create("security_notices", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("kind");
            table.string("user_agent").nullable();
            table.timestamps();

            table.index(["user_id"]);
        })
        .await
}
