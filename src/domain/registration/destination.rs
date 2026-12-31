//! Where a signed-in account that asks for registration belongs.

use crate::domain::login::{self, Unfinished};
use crate::domain::profiles;
use crate::models::{AccountStatus, User};

/// In order of priority: a restriction comes before any step still to be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationDestination {
    Restricted,
    Email,
    Questionnaire,
    Home,
}

impl RegistrationDestination {
    pub fn path(self) -> &'static str {
        match self {
            // The session guard ends a frozen account's session and says why there.
            Self::Restricted => "/login",
            Self::Email => "/email/verify",
            Self::Questionnaire => "/onboarding",
            Self::Home => "/feed",
        }
    }
}

pub async fn destination(user: &User) -> laravel::Result<RegistrationDestination> {
    if user.is_frozen() {
        return Ok(RegistrationDestination::Restricted);
    }
    check_integrity(user).await?;

    Ok(match login::unfinished(user).await? {
        Some(Unfinished::Email) => RegistrationDestination::Email,
        Some(Unfinished::Questionnaire) => RegistrationDestination::Questionnaire,
        None => RegistrationDestination::Home,
    })
}

/// Whether the status and the rest of the account agree. `pending_email` with a confirmed
/// address is the normal state while the questionnaire is open; an active account without a
/// confirmed address, or a pending one that already has a profile, is not. Such an account
/// gains nothing, and the diagnostic names only the account and the code.
pub async fn check_integrity(user: &User) -> laravel::Result<bool> {
    let code = match user.status {
        AccountStatus::Active if user.email_verified_at.is_none() => "account.active_unverified",
        AccountStatus::PendingEmail if profiles::find(user.id).await?.is_some() => "account.pending_with_profile",
        _ => return Ok(true),
    };
    tracing::error!(code, user_id = user.id, "account state does not add up");

    Ok(false)
}
