//! How long a handle stays put, stays reserved and keeps redirecting.

pub struct HandleConfig {
    /// Days between two changes of a handle.
    pub cooldown_days: u32,
    /// Days an abandoned handle is kept from everyone else.
    pub reservation_days: u32,
    /// Days the old address forwards to the new one, when the owner asks for that.
    pub redirect_days: u32,
}
