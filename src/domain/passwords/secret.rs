//! A password as a form sends it. The framework's `Password` refuses what is longer than the 72
//! bytes bcrypt reads, so the project has its own, whose limits are the policy's. Field names stay
//! `password`, `password_confirmation` and `current_password`, which the framework never flashes
//! back or prints.

use std::fmt;

use serde::{Deserialize, Deserializer};

#[derive(Clone, laravel::Newtype)]
pub struct Secret(String);

impl Secret {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret([redacted])")
    }
}

impl AsRef<str> for Secret {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<String> for Secret {
    fn from(password: String) -> Self {
        Self(password)
    }
}

impl From<&str> for Secret {
    fn from(password: &str) -> Self {
        Self(password.to_owned())
    }
}
