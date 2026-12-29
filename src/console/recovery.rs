use laravel::console::{Console, command};

use crate::models::RecoveryRequest;

/// List the requests of people who lost access to their email, newest first.
#[command("recovery:list")]
pub async fn list_recovery_requests(console: &mut Console) -> laravel::Result<()> {
    for request in RecoveryRequest::query()
        .latest(RecoveryRequest::created_at)
        .limit(100)
        .get()
        .await?
    {
        console.line(format!(
            "#{} {} account={} contact={}\n{}",
            request.id, request.created_at, request.account_email, request.contact_email, request.details
        ));
    }

    Ok(())
}
