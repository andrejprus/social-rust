use laravel::console::{Console, command};

use crate::domain::retention;

/// Delete reset links, handled recovery requests, forgotten browsers and security notices that
/// are older than they are kept.
#[command("auth:prune")]
async fn prune_auth(console: &mut Console) -> laravel::Result<()> {
    let pruned = retention::prune_sign_in_records().await?;
    console.line(format!("{pruned}"));

    Ok(())
}
