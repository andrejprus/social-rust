use laravel::console::{Console, command};

use crate::domain::posts::schedule;

/// Send out the scheduled posts whose time has come.
#[command("posts:dispatch-due")]
async fn dispatch_posts(console: &mut Console) -> laravel::Result<()> {
    let queued = schedule::dispatch_due().await?;
    console.info(format!("Queued {queued} posts."));

    Ok(())
}
