use laravel::console::{Console, command};

use crate::config::verification::VerificationConfig;
use crate::domain::email_verification;

/// Delete registrations whose email address was never confirmed.
#[command("accounts:purge-unverified")]
async fn purge_unverified(console: &mut Console) -> laravel::Result<()> {
    let days = laravel::config().section::<VerificationConfig>().purge_after_days;
    let purged = email_verification::purge_unverified(days).await?;
    console.line(format!("{purged}"));

    Ok(())
}
