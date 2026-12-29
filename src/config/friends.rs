//! The limits of friend requests and introductions.

pub struct FriendsConfig {
    /// Days until an unanswered request lapses.
    pub request_expiry_days: u32,
    /// Days before a declined person may ask again.
    pub cooldown_days: u32,
    /// How many of one's requests may wait for an answer at once.
    pub pending_limit: u64,
    /// How many requests one may send within an hour before it counts as mass sending.
    pub burst_per_hour: u32,
    /// Days an introduction waits for both answers.
    pub introduction_days: u32,
}
