use laravel::console::{Console, command};

use crate::domain::invitations::{self, delivery};

/// Send the one reminder of unused invitations and drop those that ended long ago.
#[command("invitations:maintenance")]
async fn invitation_maintenance(console: &mut Console) -> laravel::Result<()> {
    let reminded = delivery::remind().await?;
    let pruned = invitations::prune().await?;
    console.line(format!("{reminded} {pruned}"));

    Ok(())
}
