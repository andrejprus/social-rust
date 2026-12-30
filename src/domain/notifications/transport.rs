//! The way a push leaves. No transport reaches a browser vendor: `log` only notes that one
//! would go, and `fake` keeps what was sent in the cache, answering as a test asked.

use laravel::time::ToSpan;
use laravel::{cache, str};
use serde_json::Value;

use crate::config::notifications::{NotificationsConfig, TRANSPORT_FAKE, TRANSPORT_LOG};
use crate::models::PushSubscription;

/// What a push service answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Response {
    /// Taken, under this name where the service gives one.
    Accepted(String),
    /// Worth asking again later.
    Temporary(u16),
    /// Refused for good.
    Refused(u16),
    /// The service no longer knows the subscription.
    Gone,
}

/// How a push service's status reads.
pub fn classify(status: u16, location: Option<&str>) -> Response {
    match status {
        200..=299 => Response::Accepted(location.map_or_else(|| str::random(20), str::to_owned)),
        404 | 410 => Response::Gone,
        408 | 429 | 500..=599 => Response::Temporary(status),
        _ => Response::Refused(status),
    }
}

/// Where the `fake` transport reads the status to answer with.
pub fn fake_status_key(subscription: u64) -> String {
    format!("push:fake:status:{subscription}")
}

/// Where the `fake` transport keeps what it sent.
pub fn fake_sent_key(subscription: u64) -> String {
    format!("push:fake:sent:{subscription}")
}

/// Sends the payload to one browser. The address and keys stay in here: nothing of them is
/// logged.
pub async fn send(subscription: &PushSubscription, payload: &Value) -> laravel::Result<Response> {
    let config = laravel::config();
    match config.section::<NotificationsConfig>().push_transport.as_str() {
        TRANSPORT_LOG => {
            tracing::info!(subscription = subscription.id, "push not sent: the log transport");

            Ok(classify(201, None))
        }
        TRANSPORT_FAKE => {
            let status: u16 = cache::get(&fake_status_key(subscription.id)).await?.unwrap_or(201);
            if (200..300).contains(&status) {
                let key = fake_sent_key(subscription.id);
                let mut sent: Vec<Value> = cache::get(&key).await?.unwrap_or_default();
                sent.push(payload.clone());
                cache::put(&key, &sent, 1.hour()).await?;
            }

            Ok(classify(status, None))
        }
        _ => Ok(Response::Refused(0)),
    }
}
