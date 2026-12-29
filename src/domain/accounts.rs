//! Whether an account takes part in the site right now. Everything that shows one person to
//! another asks here, so a frozen or unfinished account is shown nowhere.

use laravel::db::{Condition, col};

use crate::models::{AccountStatus, User};

pub fn is_visible(user: &User) -> bool {
    user.status == AccountStatus::Active && !user.is_frozen()
}

/// The same rule for a query over `users`.
pub fn visible() -> Condition {
    col("users.status").eq("active")
        & (col("users.frozen_until").is_null() | col("users.frozen_until").le(laravel::now().timestamp()))
}
