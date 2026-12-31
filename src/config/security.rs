/// How many of something within how long.
#[derive(Clone, Copy)]
pub struct LoginWindow {
    pub tries: u32,
    pub minutes: i64,
}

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
    /// Hours a change of address may take before it has to be started again.
    pub email_change_hours: i64,
    /// Minutes a mailed code can be used.
    pub code_minutes: i64,
    /// Days a finished change of address can be taken back from the one it left.
    pub email_revert_days: i64,
    /// Sign-in forms sent from one network, on any accounts.
    pub login_source: LoginWindow,
    /// Tries of one typed address or handle, from anywhere, whether an account goes by it.
    pub login_input: LoginWindow,
    /// Wrong passwords of one account, by address and handle together.
    pub login_failures: LoginWindow,
}
