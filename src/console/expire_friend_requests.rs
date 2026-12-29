use laravel::console::{Console, command};

use crate::domain::friends::requests;
use crate::domain::shared::{self, Source};

/// Mark the friend requests whose time ran out.
#[command("friends:expire-requests")]
async fn expire_friend_requests(console: &mut Console) -> laravel::Result<()> {
    let expired = requests::expire().await?;
    if expired > 0 {
        shared::changed(Source::Graph).await?;
    }
    console.line(format!("{expired}"));

    Ok(())
}
