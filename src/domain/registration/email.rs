//! One sign-in address: how it is read, and the key that keeps it to one account.

use std::fmt;

use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46};
use laravel::validation::{Field, RuleError, ValidationRule};

/// The limits of the mail transport, in bytes of the address as it is sent.
pub const LOCAL_BYTES: usize = 64;
pub const ADDRESS_BYTES: usize = 254;

/// The local part as typed, `+` and dots included, and the domain in lower-case ASCII.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailAddress {
    local: String,
    domain: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailError {
    Required,
    Format,
    /// A well-formed address the mail transport cannot carry: a quoted or non-ASCII name, or an
    /// address in square brackets.
    Unsupported,
    /// The domain cannot be turned into the form mail is sent to.
    Domain,
    TooLong,
}

impl EmailError {
    pub fn message(self) -> String {
        match self {
            Self::Required => laravel::lang::get!("registration.email_required"),
            Self::Format => laravel::lang::get!("registration.email_format"),
            Self::Unsupported => laravel::lang::get!("registration.email_unsupported"),
            Self::Domain => laravel::lang::get!("registration.email_domain"),
            Self::TooLong => laravel::lang::get!("registration.email_too_long"),
        }
    }
}

impl EmailAddress {
    pub fn parse(typed: &str) -> Result<Self, EmailError> {
        // Refused before anything is trimmed: a line break here is never a slip of the hand.
        if typed.contains(['\r', '\n', '\0']) {
            return Err(EmailError::Format);
        }
        let address = typed.trim();
        if address.is_empty() {
            return Err(EmailError::Required);
        }
        if address.starts_with('"') && address.contains("\"@") {
            return Err(EmailError::Unsupported);
        }
        let Some((local, domain)) = address.split_once('@') else {
            return Err(EmailError::Format);
        };
        if domain.contains('@')
            || address.chars().any(|c| c.is_whitespace() || c.is_control())
            || address.contains(['<', '>', ',', ';', '"', '(', ')', '\\', ':'])
        {
            return Err(EmailError::Format);
        }
        if local.is_empty() || local.starts_with('.') || local.ends_with('.') || local.contains("..") {
            return Err(EmailError::Format);
        }
        if !local.is_ascii() {
            return Err(EmailError::Unsupported);
        }
        if !local
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.".contains(&byte))
        {
            return Err(EmailError::Format);
        }
        if domain.starts_with('[') {
            return Err(EmailError::Unsupported);
        }
        if domain.contains(['[', ']']) || domain.split('.').any(str::is_empty) || !domain.contains('.') {
            return Err(EmailError::Format);
        }
        let domain = Uts46::new()
            .to_ascii(
                domain.as_bytes(),
                AsciiDenyList::STD3,
                Hyphens::Check,
                DnsLength::Verify,
            )
            .map_err(|_| EmailError::Domain)?
            .into_owned();
        if local.len() > LOCAL_BYTES || local.len() + 1 + domain.len() > ADDRESS_BYTES {
            return Err(EmailError::TooLong);
        }

        Ok(Self {
            local: local.to_owned(),
            domain,
        })
    }

    pub fn local(&self) -> &str {
        &self.local
    }

    pub fn domain(&self) -> &str {
        &self.domain
    }
}

impl fmt::Display for EmailAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}@{}", self.local, self.domain)
    }
}

/// The one form of an address by which it is stored, compared and looked up. What is not an
/// address is only trimmed, so that a sign-in with it ends like any other wrong one.
pub fn normalize_email(typed: &str) -> String {
    EmailAddress::parse(typed).map_or_else(|_| typed.trim().to_owned(), |address| address.to_string())
}

/// The rule of the sign-up form's address field, also for a field left out.
pub struct EmailRule;

impl ValidationRule for EmailRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let typed = field.value.and_then(|value| value.as_str()).unwrap_or_default();
        match EmailAddress::parse(typed) {
            Ok(_) => Ok(()),
            Err(error) => Err(field.reject(error.message())),
        }
    }
}
