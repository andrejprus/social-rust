//! Tells the owner when the framework changes how their account is protected.

use laravel::auth::events::{PasswordUpdated, RecoveryCodeUsed, TwoFactorDisabled, TwoFactorEnabled};
use laravel::event::{Event, listener};

use crate::domain::security::{self, SecurityEvent};
use crate::models::User;

#[listener]
pub async fn tell_of_new_password(event: Event<PasswordUpdated<User>>) -> laravel::Result<()> {
    security::tell(&event.user, SecurityEvent::PasswordChanged).await
}

#[listener]
pub async fn tell_of_two_factor_enabled(event: Event<TwoFactorEnabled<User>>) -> laravel::Result<()> {
    security::tell(&event.user, SecurityEvent::TwoFactorEnabled).await
}

#[listener]
pub async fn tell_of_two_factor_disabled(event: Event<TwoFactorDisabled<User>>) -> laravel::Result<()> {
    security::tell(&event.user, SecurityEvent::TwoFactorDisabled).await
}

#[listener]
pub async fn tell_of_recovery_code_used(event: Event<RecoveryCodeUsed<User>>) -> laravel::Result<()> {
    security::tell(&event.user, SecurityEvent::RecoveryCodeUsed).await
}
