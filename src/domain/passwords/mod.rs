//! What a new password must satisfy. Signing in never applies these rules, so older passwords keep
//! working.

mod argon;
pub mod hashing;
mod secret;

pub use secret::Secret;

use std::collections::HashSet;
use std::sync::LazyLock;

use laravel::lang;
use laravel::validation::{Field, Message, RuleError, ValidationRule};
use serde::Serialize;

use crate::config::passwords::PasswordsConfig;
use crate::domain::login::{Identifier, identify};
use crate::domain::profiles;
use crate::domain::registration::{EmailAddress, normalize_email};
use crate::models::User;

/// Its origin and licence are recorded beside it.
static COMMON: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("common-passwords.txt").lines().collect());

/// No policy asks for less, and the list of common passwords holds nothing shorter.
const LEAST_MIN_LENGTH: usize = 8;

/// The policy in force, as the forms that choose a password are told it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordPolicy {
    /// Changes whenever anything that decides about a password does.
    pub version: String,
    /// Counted in characters (Unicode scalar values).
    pub min_length: usize,
    pub max_length: usize,
    /// Counted in UTF-8 bytes; every password of `max_length` characters fits.
    pub max_bytes: usize,
    pub reveal_seconds: u32,
}

const REVEAL_SECONDS: u32 = 10;

/// How long a shown password stays readable, on every password field. An unusable setting is no
/// reason to stop anything.
pub fn reveal_seconds() -> u32 {
    laravel::config()
        .section::<PasswordsConfig>()
        .reveal_seconds
        .filter(|seconds| *seconds > 0)
        .unwrap_or(REVEAL_SECONDS)
}

/// Changed with the list of common passwords.
const LIST_VERSION: &str = "2026-12-31.2";

/// The configured policy, or `None` where the configuration makes no sense. Signing in never asks.
pub fn policy() -> Option<PasswordPolicy> {
    let policy = build(laravel::config().section::<PasswordsConfig>());
    if policy.is_none() {
        tracing::warn!("the password policy is not usable: no new password is taken");
    }

    policy
}

fn build(config: &PasswordsConfig) -> Option<PasswordPolicy> {
    let (min_length, max_length, max_bytes) = (config.min_length?, config.max_length?, config.max_bytes?);
    let room = max_length.checked_mul(4)?;
    if min_length < LEAST_MIN_LENGTH || min_length > max_length || max_bytes < room || max_bytes > TRANSPORT_MAX_BYTES {
        return None;
    }

    Some(PasswordPolicy {
        version: format!("{min_length}.{max_length}.{max_bytes}.{LIST_VERSION}"),
        min_length,
        max_length,
        max_bytes,
        reveal_seconds: reveal_seconds(),
    })
}

/// Whether the password is, whole, a name the account signs in with: its address, or its handle
/// with or without the `@`. Compared as signing in compares them; the password is not trimmed.
pub fn is_login(password: &str, email: &str, handle: Option<&str>) -> bool {
    if password.trim() != password {
        return false;
    }
    match identify(password) {
        Identifier::Email(address) => !email.is_empty() && normalize_email(address) == normalize_email(email),
        Identifier::Handle(name) => {
            handle.is_some_and(|handle| !handle.is_empty() && name.to_lowercase() == handle.to_lowercase())
        }
    }
}

/// `is_login` for a stored account. Only ask for someone who has proved to own it, as the answer
/// says something about the account.
pub async fn matches_account(password: &str, user: &User) -> laravel::Result<bool> {
    let handle = profiles::find(user.id).await?.map(|profile| profile.handle);

    Ok(is_login(password, &user.email, handle.as_deref()))
}

/// The whole password, exactly as typed: the list holds the usual spellings and capitals itself.
fn is_common(password: &str) -> bool {
    COMMON.contains(password)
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
        // With nothing in the first field, that field says what is missing.
        let first = field
            .get("password")
            .and_then(|value| value.as_str())
            .filter(|first| !first.is_empty());
        match sent(field) {
            Some("") => Err(field.reject(lang::get!("password_confirmation.required"))),
            Some(value) if !one_line(value) => Err(field.reject(lang::get!("password.invalid_format"))),
            Some(value) if first.is_some_and(|first| first != value) => {
                Err(field.reject(lang::get!("password_confirmation.mismatch")))
            }
            _ => Ok(()),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// The rule for a new password. The form's own address is the only name it is compared with here;
/// where the owner of an account is known, the handler compares that account's names too.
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
        let Some(policy) = policy() else {
            return Err(field.reject(lang::get!("password.policy_unavailable")));
        };
        if password.len() > TRANSPORT_MAX_BYTES {
            return Err(field.reject(lang::get!("password.over_limit")));
        }
        let text = |name: &str| field.get(name).and_then(|value| value.as_str());
        // The page showed other bounds than those now in force.
        let outdated = text("policy_version").is_some_and(|shown| shown != policy.version);
        let characters = password.chars().count();
        let email = text("email").filter(|email| EmailAddress::parse(email).is_ok());

        if characters < policy.min_length || characters > policy.max_length || password.len() > policy.max_bytes {
            if outdated {
                Err(field.reject(lang::get!("password.policy_changed")))
            } else if characters < policy.min_length {
                Err(field
                    .reject(Message::new(lang::get!("password.too_short")).with("min", policy.min_length.to_string())))
            } else {
                Err(field
                    .reject(Message::new(lang::get!("password.too_long")).with("max", policy.max_length.to_string())))
            }
        } else if email.is_some_and(|email| is_login(password, email, None)) {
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
