//! Whether an account may be let in, and into what. The password step, the second factor, the
//! completion of a sign-in and every request of a session ask here.

use laravel::time::Timestamp;

use crate::models::User;

/// What a sign-in lets into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Member,
    /// The address is not confirmed yet: confirming it and little else.
    VerificationOnly,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Member => "member",
            Self::VerificationOnly => "verification_only",
        }
    }
}

/// Barred until then.
#[derive(Debug)]
pub struct Barred {
    pub until: Timestamp,
}

/// The scope the account is let into as it stands. A ban goes before everything else.
///
/// Whatever bars an account or lets it back raises `security_version`, which the sessions and
/// sign-ins under way are compared with. A model update of `frozen_until` does that by itself;
/// a query-level one would have to raise it too.
pub fn admit(user: &User) -> Result<Scope, Barred> {
    if let Some(until) = user.frozen() {
        return Err(Barred { until });
    }

    Ok(if user.email_verified_at.is_some() {
        Scope::Member
    } else {
        Scope::VerificationOnly
    })
}
