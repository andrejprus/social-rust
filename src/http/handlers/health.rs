//! Whether the store behind sessions, limits, locks and the queue answers. Monitoring asks it;
//! `/up` only says that the application boots.

use laravel::cache;
use laravel::prelude::*;
use serde_json::{Value, json};

/// Writes to the cache and reads it back. A store that does not answer fails the request as
/// unavailable, which is logged with the reason.
pub async fn show() -> laravel::Result<Json<Value>> {
    cache::put("health", true, 1.minute()).await?;
    let stored = cache::get::<bool>("health").await?.unwrap_or(false);
    laravel::abort_unless(stored, 503)?;

    Ok(Json(json!({ "ok": true })))
}
