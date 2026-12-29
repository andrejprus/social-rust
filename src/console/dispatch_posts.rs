use laravel::console::{Console, command};

use crate::domain::posts::{expiry, schedule};

/// Send out the scheduled posts whose time has come and close those whose time is over.
#[command("posts:dispatch-due")]
async fn dispatch_posts(console: &mut Console) -> laravel::Result<()> {
    let queued = schedule::dispatch_due().await?;
    expiry::look_after().await?;
    console.info(format!("Queued {queued} posts."));

    Ok(())
}
