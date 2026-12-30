/// The limits on being signed in.
pub struct SecurityConfig {
    /// Hours after a sign-in by password at which the session ends, however busy it is.
    pub session_absolute_hours: i64,
    /// Sessions one account may have open. Zero sets no limit.
    pub max_sessions: u64,
    /// Minutes a confirmed password counts for dangerous changes.
    pub fresh_auth_minutes: u64,
    /// Days an ended session stays in the list.
    pub session_record_days: i64,
}
