//! News by email that was asked for while registering.

use laravel::db;
use laravel::model::{create, update};

use crate::domain::registration;
use crate::models::{NewsletterRequest, User};

/// Notes the wish. Nothing is subscribed and no address goes to any list.
pub async fn request(user_id: u64, offer: &str) -> laravel::Result<()> {
    create!(NewsletterRequest {
        user_id: user_id,
        offer: offer,
        source: "registration",
        requested_at: laravel::now().timestamp(),
    })
    .await?;

    Ok(())
}

/// Takes back what is still waiting. A later confirmation of the address does not bring it back.
pub async fn cancel(user_id: u64) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    update!(
        NewsletterRequest::query()
            .filter(NewsletterRequest::user_id.eq(user_id))
            .filter(NewsletterRequest::confirmed_at.is_null())
            .filter(NewsletterRequest::cancelled_at.is_null()) {
            cancelled_at: Some(now),
        }
    )
    .await?;

    Ok(())
}

/// Turns a waiting request into a subscription, once: the address has been shown to be the
/// asker's own.
pub async fn confirm(user_id: u64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let taken = update!(
            NewsletterRequest::query()
                .filter(NewsletterRequest::user_id.eq(user_id))
                .filter(NewsletterRequest::confirmed_at.is_null())
                .filter(NewsletterRequest::cancelled_at.is_null()) {
                confirmed_at: Some(now),
            }
        )
        .await?;
        if taken > 0 {
            update!(User::query().filter(User::id.eq(user_id)) { newsletter: true }).await?;
            registration::record_newsletter(user_id).await?;
        }

        Ok(())
    })
    .await
}
