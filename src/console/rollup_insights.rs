use laravel::console::{Console, command};

use crate::domain::insights::rollup;

/// Work out the daily reach that is still open and remove views older than they are kept.
#[command("insights:rollup")]
async fn rollup_insights(console: &mut Console) -> laravel::Result<()> {
    let days = rollup::pending().await?;
    let pruned = rollup::prune().await?;
    console.info(format!("Worked out {days} days, removed {pruned} old records."));

    Ok(())
}
