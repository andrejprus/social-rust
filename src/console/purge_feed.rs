use laravel::console::{Console, command};

use crate::domain::feed::{reads, sync};

/// Take out of the reading histories what is older than its reader keeps it.
#[command("feed:purge")]
async fn purge_feed(console: &mut Console) -> laravel::Result<()> {
    let removed = reads::purge().await?;
    sync::purge().await?;
    console.info(format!("Removed {removed} history entries."));

    Ok(())
}
