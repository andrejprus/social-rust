use laravel::console::{Console, command};

use crate::config::verification::VerificationConfig;
use crate::domain::email_verification;

/// Report registrations whose email address was never confirmed. Deletes nothing unless asked
/// to with `--delete`, which nothing does by itself.
#[command("accounts:purge-unverified")]
async fn purge_unverified(console: &mut Console, #[arg(long)] delete: bool) -> laravel::Result<()> {
    let days = laravel::config().section::<VerificationConfig>().purge_after_days;
    if delete {
        let deleted = email_verification::purge_unverified(days).await?;
        console.line(format!("deleted: {deleted}"));
    } else {
        let found = email_verification::count_unverified(days).await?;
        console.line(format!(
            "unconfirmed for more than {days} days: {found}; nothing was deleted (--delete removes them)"
        ));
    }

    Ok(())
}
