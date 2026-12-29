use laravel::console::{Console, command};
use laravel::db::col;

use crate::domain::feed::{reads, sync};
use crate::models::FeedWindow;

/// Take out of the reading histories what is older than its reader keeps it.
#[command("feed:purge")]
async fn purge_feed(console: &mut Console) -> laravel::Result<()> {
    let removed = reads::purge().await?;
    sync::purge().await?;
    FeedWindow::query()
        .filter(col("feed_windows.expires_at").le(laravel::now().timestamp()))
        .delete()
        .await?;
    console.info(format!("Removed {removed} history entries."));

    Ok(())
}
