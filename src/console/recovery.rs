use laravel::console::{Console, command};

use crate::domain::password_reset;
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
        let status = if request.handled_at.is_some() {
            "handled"
        } else {
            "open"
        };
        console.line(format!(
            "#{} {status} {} account={} contact={}\n{}",
            request.id, request.created_at, request.account_email, request.contact_email, request.details
        ));
    }

    Ok(())
}

/// Mark a recovery request as dealt with.
#[command("recovery:handle")]
pub async fn handle_recovery_request(id: u64, console: &mut Console) -> laravel::Result<()> {
    let line = if password_reset::handle_recovery(id).await? {
        "handled"
    } else {
        "no open request has that number"
    };
    console.line(line);

    Ok(())
}
