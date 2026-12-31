//! What a new password must satisfy. Signing in never applies these rules, so older passwords keep
//! working.

mod argon;
pub mod hashing;
mod secret;

pub use secret::Secret;

use std::collections::HashSet;
use std::sync::LazyLock;

use laravel::hash::MAX_PASSWORD_BYTES;
use laravel::lang;
use laravel::validation::{Field, Message, RuleError, ValidationRule};
use serde::Serialize;

use crate::domain::profiles;
use crate::models::User;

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

/// Whether the password is one of the things the account is known by: a name, the handle, the
/// address or the part of the address before the `@`.
pub fn matches_identity(password: &str, email: &str, names: &[&str]) -> bool {
    let local = email.rsplit_once('@').map_or("", |(local, _)| local);

    [email, local]
        .iter()
        .chain(names)
        .any(|login| matches_login(password, login))
}

/// `matches_identity` for a stored account. Only ask for someone who has proved to own it, as the
/// answer says something about the account.
pub async fn matches_account(password: &str, user: &User) -> laravel::Result<bool> {
    let handle = profiles::find(user.id).await?.map(|profile| profile.handle);
    let handle = handle.unwrap_or_default();

    Ok(matches_identity(
        password,
        &user.email,
        &[
            &handle,
            &format!("@{handle}"),
            &user.name,
            &user.first_name,
            &user.last_name,
        ],
    ))
}

fn is_common(password: &str) -> bool {
    COMMON.contains(password.to_lowercase().as_str())
}

/// The most bytes taken of any password, a stored one included: protection against overload, not
/// a rule for choosing.
pub const TRANSPORT_MAX_BYTES: usize = 512;

/// What a secret field holds, as it was sent. `None` where the value is not text, which the
/// field's type already refuses. All spaces are a value: a password is never trimmed.
fn sent<'a>(field: &Field<'a>) -> Option<&'a str> {
    match field.value {
        None => Some(""),
        Some(value) if value.is_null() => Some(""),
        Some(value) => value.as_str(),
    }
}

fn one_line(value: &str) -> bool {
    !value.contains(['\r', '\n'])
}

/// A password that exists already: there, one line, and within what is taken at all. No rule for
/// choosing one is applied, so that older passwords keep working.
pub struct ExistingPassword;

impl ValidationRule for ExistingPassword {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match sent(field) {
            Some("") => Err(field.reject(lang::get!("password.required"))),
            Some(value) if !one_line(value) => Err(field.reject(lang::get!("password.invalid_format"))),
            Some(value) if value.len() > TRANSPORT_MAX_BYTES => Err(field.reject(lang::get!("password.over_limit"))),
            _ => Ok(()),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// The repeat of the field `password`, compared exactly.
pub struct Confirmation;

impl ValidationRule for Confirmation {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let first = field.get("password").and_then(|value| value.as_str());
        match sent(field) {
            Some("") => Err(field.reject(lang::get!("password_confirmation.required"))),
            Some(value) if !one_line(value) => Err(field.reject(lang::get!("password.invalid_format"))),
            Some(value) if first != Some(value) => Err(field.reject(lang::get!("password_confirmation.mismatch"))),
            _ => Ok(()),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// The rule for a new password.
pub struct NewPassword;

impl ValidationRule for NewPassword {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(password) = sent(field) else {
            return Ok(());
        };
        if password.is_empty() {
            return Err(field.reject(lang::get!("password.required")));
        }
        if !one_line(password) {
            return Err(field.reject(lang::get!("password.invalid_format")));
        }
        let typed = |name| {
            field
                .get(name)
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .trim()
        };
        // What the form itself holds; the account is compared where its owner is known.
        let (first, last) = (typed("first_name"), typed("last_name"));
        let display = typed("display_name");
        let full = format!("{first} {last}");

        if password.chars().count() < POLICY.min_length {
            Err(field.reject(Message::new(lang::get!("password.too_short")).with("min", POLICY.min_length.to_string())))
        } else if password.len() > POLICY.max_bytes {
            Err(field.reject(lang::get!("password.over_limit")))
        } else if matches_identity(password, typed("email"), &[first, last, &full, display]) {
            Err(field.reject(lang::get!("password.same_as_login")))
        } else if is_common(password) {
            Err(field.reject(lang::get!("password.common")))
        } else {
            Ok(())
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}
