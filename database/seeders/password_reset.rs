use laravel::db::seeder;

use crate::models::{PasswordReset, RecoveryRequest, User};

/// Reset links in every state, and contact requests to read. It creates no accounts: the links go
/// to the first account there is.
#[seeder]
pub async fn password_reset_states() -> laravel::Result<()> {
    super::ensure_not_production(&laravel::config().app.env)?;

    if let Some(user) = User::first_where(User::id.gt(0)).await? {
        let link = || PasswordReset::factory().for_(PasswordReset::user, &user);
        link().create().await?;
        link().used().create().await?;
        link().expired().create().await?;
        link().replaced().create().await?;
    }
    RecoveryRequest::factory().create().await?;
    RecoveryRequest::factory().handled().create().await?;

    Ok(())
}
