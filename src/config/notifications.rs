//! Which ways out of the portal an alert may take, and how fast. Both ways are off until
//! sending is set up, so that nothing is queued that would all leave at once later.

/// Push transports: `off`, `log` (writes that one would go, nothing more) and `fake` (keeps it
/// in the cache for tests). A transport that reaches a browser vendor is not built.
pub const TRANSPORT_OFF: &str = "off";
pub const TRANSPORT_LOG: &str = "log";
pub const TRANSPORT_FAKE: &str = "fake";

#[derive(Clone, Debug)]
pub struct NotificationsConfig {
    pub mail: bool,
    pub push: bool,
    pub push_transport: String,
    /// The public key a browser subscribes with. Without one nothing can be registered.
    pub push_public_key: String,
    /// The most deliveries of one channel that one run of the sender takes.
    pub mail_batch: u64,
    pub push_batch: u64,
    /// The most of one channel that may leave in a minute.
    pub mail_per_minute: u32,
    pub push_per_minute: u32,
    /// Days a finished delivery is kept.
    pub delivery_days: i64,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            mail: false,
            push: false,
            push_transport: TRANSPORT_OFF.to_owned(),
            push_public_key: String::new(),
            mail_batch: 100,
            push_batch: 200,
            mail_per_minute: 60,
            push_per_minute: 300,
            delivery_days: 30,
        }
    }
}

impl NotificationsConfig {
    /// Whether pushes are queued at all.
    pub fn push_active(&self) -> bool {
        self.push && [TRANSPORT_LOG, TRANSPORT_FAKE].contains(&self.push_transport.as_str())
    }

    /// Whether a browser can be registered.
    pub fn push_offered(&self) -> bool {
        self.push_active() && !self.push_public_key.is_empty()
    }
}
