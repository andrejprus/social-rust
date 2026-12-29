//! Following and muting the branches of a discussion.

use super::Access;

/// A question of this branch was answered.
pub async fn solved(_access: &Access, _root: u64) -> laravel::Result<()> {
    Ok(())
}
