use laravel::console::{Console, command};

use crate::domain::email_verification;

/// Report registrations that were not confirmed by their deadline. Deletes nothing unless asked
/// to with `--delete`, which nothing does by itself.
#[command("accounts:purge-unverified")]
async fn purge_unverified(console: &mut Console, #[arg(long)] delete: bool) -> laravel::Result<()> {
    let sweep = if delete {
        email_verification::purge_unverified().await?
    } else {
        email_verification::count_unverified().await?
    };
    console.line(format!(
        "past their deadline: {}; removable: {}; kept for review: {}",
        sweep.due, sweep.removable, sweep.kept
    ));
    console.line(format!(
        "unconfirmed with no deadline, never removed: {}",
        sweep.undated
    ));
    if let Some(oldest) = sweep.oldest {
        console.line(format!("earliest deadline among them: {oldest}"));
    }
    if delete {
        console.line(format!("deleted: {}; failed: {}", sweep.removed, sweep.failed));
    } else {
        console.line("nothing was deleted (--delete removes the removable ones)");
    }

    Ok(())
}
