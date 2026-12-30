use laravel::console::{Console, command};

use crate::domain::profiles;

/// Write anew the profile photos stored as uploaded, without their location and camera data.
#[command("avatars:clean")]
async fn clean_avatars(console: &mut Console) -> laravel::Result<()> {
    let done = profiles::clean_avatars().await?;
    console.info(format!("Rewrote {} photos.", done.rewritten));
    if !done.unreadable.is_empty() {
        console.info(format!(
            "Left as they were, missing or unreadable, for the accounts {:?}.",
            done.unreadable
        ));
    }

    Ok(())
}
