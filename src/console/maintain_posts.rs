use laravel::console::{Console, command};

use crate::domain::posts::life;

/// Purge deleted posts whose time to be had back is over and take off expired pins.
#[command("posts:maintenance")]
async fn maintain_posts(console: &mut Console) -> laravel::Result<()> {
    let purged = life::maintain().await?;
    console.info(format!("Purged {purged} posts."));

    Ok(())
}
