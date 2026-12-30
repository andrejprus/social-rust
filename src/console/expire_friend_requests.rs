use laravel::console::{Console, command};

use crate::domain::friends::requests;

/// Mark the friend requests whose time ran out.
#[command("friends:expire-requests")]
async fn expire_friend_requests(console: &mut Console) -> laravel::Result<()> {
    let expired = requests::expire().await?;
    console.line(format!("{expired}"));

    Ok(())
}
