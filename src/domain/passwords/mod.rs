//! What a new password must satisfy. Signing in never applies these rules, so older passwords keep
//! working.

use std::collections::HashSet;
use std::sync::LazyLock;

use laravel::hash::MAX_PASSWORD_BYTES;
use laravel::lang;
use laravel::validation::{Field, Message, RuleError, ValidationRule};
use serde::Serialize;

static COMMON: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("common-passwords.txt").lines().collect());

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordPolicy {
    /// Counted in characters.
    pub min_length: usize,
    /// Counted in UTF-8 bytes: the hash reads no further, so longer input is refused, never cut.
    pub max_bytes: usize,
    /// How long a revealed password stays readable on screen.
    pub reveal_seconds: u32,
}

pub const POLICY: PasswordPolicy = PasswordPolicy {
    min_length: 8,
    max_bytes: MAX_PASSWORD_BYTES,
    reveal_seconds: 30,
};

/// Whether the password is the login itself, ignoring case and outer spaces.
pub fn matches_login(password: &str, login: &str) -> bool {
    !login.trim().is_empty() && password.trim().to_lowercase() == login.trim().to_lowercase()
}

fn is_common(password: &str) -> bool {
    COMMON.contains(password.to_lowercase().as_str())
}

/// The rule for a new password. The byte limit is enforced by the `Password` field type.
pub struct NewPassword;

impl ValidationRule for NewPassword {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(password) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };
        let login = field.get("email").and_then(|value| value.as_str()).unwrap_or_default();

        if password.chars().count() < POLICY.min_length {
            Err(field.reject(Message::new(lang::get!("password.too_short")).with("min", POLICY.min_length.to_string())))
        } else if matches_login(password, login) {
            Err(field.reject(lang::get!("password.same_as_login")))
        } else if is_common(password) {
            Err(field.reject(lang::get!("password.common")))
        } else {
            Ok(())
        }
    }
}
