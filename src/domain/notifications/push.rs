//! The browsers an account is pushed to, and what a push says. A push holds no words of its
//! source and no name: it is read on a locked screen.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use laravel::{lang, url};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::preferences::Channels;
use super::{Topic, access, delivery};
use crate::models::{Notification, PushSubscription};

pub const DESKTOP: &str = "desktop";
pub const MOBILE: &str = "mobile";
pub const BROWSERS: [&str; 5] = ["chrome", "edge", "firefox", "safari", "other"];
pub const VIBRATIONS: [&str; 3] = ["none", "short", "double"];
/// The most browsers one account keeps.
pub const MOST: u64 = 10;
/// The most bytes a push holds.
pub const PAYLOAD_LIMIT: usize = 3000;
/// How often a browser in use is noted down again.
const HEARTBEAT_MINUTES: i64 = 5;
/// The push services of the browsers. Only these are ever called: an address comes from the
/// visitor.
const HOSTS: [&str; 3] = [
    "fcm.googleapis.com",
    "updates.push.services.mozilla.com",
    "web.push.apple.com",
];
const HOST_SUFFIXES: [&str; 3] = [".push.services.mozilla.com", ".push.apple.com", ".notify.windows.com"];

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// An `https` address of a known push service, with nothing that could lead elsewhere.
pub fn allowed_endpoint(endpoint: &str) -> bool {
    let Some(rest) = endpoint.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or_default();
    let plain = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');

    plain
        && endpoint.len() <= 1000
        && !endpoint
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
        && (HOSTS.contains(&host) || HOST_SUFFIXES.iter().any(|suffix| host.ends_with(suffix)))
}

/// A key of a browser subscription: base64 for URLs.
fn is_key(key: &str) -> bool {
    (16..=200).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_+/=".contains(&b))
}

pub fn hash(endpoint: &str) -> String {
    Sha256::digest(endpoint.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Debug)]
pub struct Offered<'a> {
    pub endpoint: &'a str,
    pub p256dh: &'a str,
    pub auth: &'a str,
    pub device_class: &'a str,
    pub browser: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stored {
    Done,
    Invalid,
    TooMany,
}

async fn by_hash(endpoint_hash: &str) -> laravel::Result<Option<PushSubscription>> {
    PushSubscription::first_where(PushSubscription::endpoint_hash.eq(endpoint_hash)).await
}

/// Ties a browser to the account. One that another account held moves over, and what waited
/// for it there is dropped. Asked twice, it is stored once.
pub async fn subscribe(user: u64, device: &str, offered: Offered<'_>) -> laravel::Result<Stored> {
    let valid = allowed_endpoint(offered.endpoint)
        && is_key(offered.p256dh)
        && is_key(offered.auth)
        && [DESKTOP, MOBILE].contains(&offered.device_class)
        && BROWSERS.contains(&offered.browser);
    if !valid {
        return Ok(Stored::Invalid);
    }
    let endpoint_hash = hash(offered.endpoint);
    let held = by_hash(&endpoint_hash).await?;
    let vibration = held
        .as_ref()
        .filter(|row| row.user_id == user)
        .map_or_else(|| "none".to_owned(), |row| row.vibration.clone());
    if let Some(row) = held {
        if row.user_id == user {
            let mut row = row;
            update!(row {
                p256dh: offered.p256dh,
                auth: offered.auth,
                device: device,
                device_class: offered.device_class,
                browser: offered.browser,
                last_active_at: now(),
                expired_at: None::<Timestamp>,
            })
            .await?;

            return Ok(Stored::Done);
        }
        drop_all(vec![row]).await?;
    }
    // The browser's earlier registration with this account, under an address it gave up.
    let earlier = PushSubscription::query()
        .filter(PushSubscription::user_id.eq(user) & PushSubscription::device.eq(device))
        .get()
        .await?;
    drop_all(earlier.into_iter().collect()).await?;
    let count = PushSubscription::query()
        .filter(PushSubscription::user_id.eq(user))
        .count()
        .await?;
    if count >= MOST {
        return Ok(Stored::TooMany);
    }
    let stored = create!(PushSubscription {
        user_id: user,
        endpoint_hash: endpoint_hash,
        endpoint: offered.endpoint,
        p256dh: offered.p256dh,
        auth: offered.auth,
        device: device,
        device_class: offered.device_class,
        browser: offered.browser,
        vibration: vibration,
        last_active_at: now(),
    })
    .await;

    match stored {
        Err(error) if db::is_unique_violation(&error) => Ok(Stored::Done),
        other => other.map(|_| Stored::Done),
    }
}

/// Puts the new address of a subscription in place of the old one. `None` where the old one is
/// not this account's.
pub async fn rotate(user: u64, old: &str, offered: Offered<'_>) -> laravel::Result<Option<Stored>> {
    let Some(mut row) = by_hash(&hash(old)).await?.filter(|row| row.user_id == user) else {
        // Sent twice: the new address is already in place.
        let done = by_hash(&hash(offered.endpoint))
            .await?
            .is_some_and(|row| row.user_id == user);

        return Ok(done.then_some(Stored::Done));
    };
    if !allowed_endpoint(offered.endpoint) || !is_key(offered.p256dh) || !is_key(offered.auth) {
        return Ok(Some(Stored::Invalid));
    }
    let endpoint_hash = hash(offered.endpoint);
    let stored = update!(row {
        endpoint_hash: endpoint_hash,
        endpoint: offered.endpoint,
        p256dh: offered.p256dh,
        auth: offered.auth,
        expired_at: None::<Timestamp>,
    })
    .await;

    match stored {
        Err(error) if db::is_unique_violation(&error) => Ok(Some(Stored::Done)),
        other => other.map(|()| Some(Stored::Done)),
    }
}

pub async fn own(user: u64, id: u64) -> laravel::Result<Option<PushSubscription>> {
    PushSubscription::query()
        .filter(PushSubscription::id.eq(id) & PushSubscription::user_id.eq(user))
        .first()
        .await
}

/// `false` where there is no such subscription of theirs.
pub async fn remove(user: u64, id: u64) -> laravel::Result<bool> {
    let Some(row) = own(user, id).await? else {
        return Ok(false);
    };
    drop_all(vec![row]).await?;

    Ok(true)
}

/// Deletes subscriptions, and with them what still waited to be sent to them.
async fn drop_all(rows: Vec<PushSubscription>) -> laravel::Result<()> {
    for row in rows {
        delivery::cancel_target(row.user_id, &row.id.to_string()).await?;
        row.delete().await?;
    }

    Ok(())
}

/// Signing out: this browser is no longer pushed to.
pub async fn detach_device(user: u64, device: &str) -> laravel::Result<()> {
    let rows = PushSubscription::query()
        .filter(PushSubscription::user_id.eq(user) & PushSubscription::device.eq(device))
        .get()
        .await?;

    drop_all(rows.into_iter().collect()).await
}

/// Signing out everywhere else, or a new password: every browser but `keep` is detached.
pub async fn detach_others(user: u64, keep: Option<&str>) -> laravel::Result<()> {
    let rows = PushSubscription::query()
        .filter(PushSubscription::user_id.eq(user))
        .get()
        .await?;

    drop_all(
        rows.into_iter()
            .filter(|row| Some(row.device.as_str()) != keep)
            .collect(),
    )
    .await
}

/// Somebody signed in on a browser: what other accounts registered there no longer reaches it.
pub async fn claim_device(user: u64, device: &str) -> laravel::Result<()> {
    let rows = PushSubscription::query()
        .filter(PushSubscription::device.eq(device))
        .filter(PushSubscription::user_id.ne(user))
        .get()
        .await?;

    drop_all(rows.into_iter().collect()).await
}

/// Notes that this browser is in use, at most every few minutes.
pub async fn heartbeat(user: u64, device: &str) -> laravel::Result<()> {
    update!(
        PushSubscription::query()
            .filter(PushSubscription::user_id.eq(user) & PushSubscription::device.eq(device))
            .filter(col("push_subscriptions.last_active_at").lt(now() - HEARTBEAT_MINUTES.minutes())) {
            last_active_at: now(),
        }
    )
    .await?;

    Ok(())
}

pub async fn set_vibration(user: u64, id: u64, vibration: &str) -> laravel::Result<Option<Stored>> {
    let Some(mut row) = own(user, id).await? else {
        return Ok(None);
    };
    if !VIBRATIONS.contains(&vibration) {
        return Ok(Some(Stored::Invalid));
    }
    update!(row { vibration: vibration }).await?;

    Ok(Some(Stored::Done))
}

/// The browsers an event goes to. With `active_only` it is the one used last, if it takes it.
pub async fn targets(user: u64, channels: Channels, active_only: bool) -> laravel::Result<Vec<PushSubscription>> {
    let mut rows: Vec<PushSubscription> = PushSubscription::query()
        .filter(PushSubscription::user_id.eq(user))
        .filter(col("push_subscriptions.expired_at").is_null())
        .order_by(PushSubscription::last_active_at.desc())
        .order_by(PushSubscription::id.desc())
        .get()
        .await?
        .into_iter()
        .collect();
    if active_only {
        rows.truncate(1);
    }
    rows.retain(|row| match row.device_class.as_str() {
        MOBILE => channels.push_mobile,
        _ => channels.push_desktop,
    });

    Ok(rows)
}

/// What the screen of registrations shows: nothing that addresses a browser.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub id: u64,
    pub browser: String,
    pub device_class: String,
    pub vibration: String,
    /// The browser that asks.
    pub current: bool,
    /// The hash of its address, by which a browser recognizes its own registration.
    pub mark: String,
    pub created_at: Timestamp,
    pub last_success_at: Option<Timestamp>,
    pub expired: bool,
}

pub async fn list(user: u64, device: Option<&str>) -> laravel::Result<Vec<Registration>> {
    let rows = PushSubscription::query()
        .filter(PushSubscription::user_id.eq(user))
        .order_by(PushSubscription::last_active_at.desc())
        .get()
        .await?;

    Ok(rows
        .into_iter()
        .map(|row| Registration {
            id: row.id,
            current: Some(row.device.as_str()) == device,
            mark: row.endpoint_hash,
            browser: row.browser,
            device_class: row.device_class,
            vibration: row.vibration,
            created_at: row.created_at,
            last_success_at: row.last_success_at,
            expired: row.expired_at.is_some(),
        })
        .collect())
}

fn pattern(vibration: &str) -> Vec<u32> {
    match vibration {
        "short" => vec![200],
        "double" => vec![100, 80, 100],
        _ => Vec::new(),
    }
}

/// Our own picture for a topic; nothing is fetched from elsewhere.
pub fn icon(topic: Option<Topic>) -> String {
    format!("/notification-icons/{}.png", topic.map_or("summary", Topic::as_str))
}

/// Cuts the words until the whole fits.
pub fn fit(mut payload: Value) -> Value {
    while payload.to_string().len() > PAYLOAD_LIMIT {
        let longest = ["body", "title", "target"]
            .into_iter()
            .max_by_key(|key| payload[*key].as_str().map_or(0, str::len))
            .unwrap_or("body");
        let text = payload[longest].as_str().unwrap_or_default();
        if text.is_empty() {
            break;
        }
        let cut: String = text.chars().take(text.chars().count() / 2).collect();
        payload[longest] = json!(cut);
    }

    payload
}

fn path(address: &str) -> String {
    let origin = url::to("/");

    address
        .strip_prefix(origin.trim_end_matches('/'))
        .unwrap_or(address)
        .to_owned()
}

fn base(title: String, body: String, topic: Option<Topic>, vibration: &str) -> Value {
    json!({
        "title": title,
        "body": body,
        "icon": icon(topic),
        "vibrate": pattern(vibration),
    })
}

/// The push of one event. `receipt` comes back when a browser has it.
pub async fn about(row: &Notification, receipt: &str, vibration: &str) -> laravel::Result<Value> {
    let topic = Topic::parse(&row.topic);
    let body = lang::get!(&format!("push.body_{}", row.topic));
    let mut payload = base(laravel::config().app.name.clone(), body, topic, vibration);
    let target = access::resolve(row.user_id, row).await?.map(|shown| path(&shown.url));
    payload["tag"] = json!(row.group_key);
    payload["id"] = json!(row.id);
    payload["receipt"] = json!(receipt);
    payload["url"] = json!(format!("/notifications/{}/open", row.id));
    payload["target"] = json!(target.unwrap_or_default());
    payload["actions"] = json!([
        { "action": "read", "title": lang::get!("push.action_read") },
        { "action": "snooze", "title": lang::get!("push.action_snooze") },
    ]);

    Ok(fit(payload))
}

/// One push for everything that was held back together.
pub fn summary(count: usize, receipt: &str, vibration: &str) -> Value {
    let body = lang::get!("push.body_summary", count = count);
    let mut payload = base(laravel::config().app.name.clone(), body, None, vibration);
    payload["tag"] = json!("summary");
    payload["receipt"] = json!(receipt);
    payload["url"] = json!("/notifications?status=new");

    fit(payload)
}

/// A push asked for to see that it arrives.
pub fn trial(vibration: &str) -> Value {
    let mut payload = base(
        laravel::config().app.name.clone(),
        lang::get!("push.body_test"),
        None,
        vibration,
    );
    payload["tag"] = json!("test");
    payload["url"] = json!("/settings/notifications");

    fit(payload)
}
