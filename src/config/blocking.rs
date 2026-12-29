//! What happens after a block ends.

pub struct BlockingConfig {
    /// Days before either person may send the other a request again.
    pub request_pause_days: u32,
}
