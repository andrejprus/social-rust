use laravel::console::{Console, command};

use crate::domain::lost_jobs;

/// Ask again for queued work that never happened.
#[command("jobs:recover")]
async fn recover_jobs(console: &mut Console) -> laravel::Result<()> {
    let asked = lost_jobs::ask_again().await?;
    console.info(format!("Asked again for {asked} jobs."));

    Ok(())
}
