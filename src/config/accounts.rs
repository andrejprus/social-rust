/// Who is told about requests for help, and how long the records of signing in are kept.
pub struct AccountsConfig {
    /// Mailed when a new account recovery request waits. Nobody when unset.
    pub recovery_alert_email: Option<String>,
    /// Days a reset link is kept after it ran out.
    pub password_reset_days: i64,
    /// Days a recovery request is kept after it was handled. Open ones stay.
    pub recovery_request_days: i64,
    /// Days a browser stays known after it last signed in.
    pub login_device_days: i64,
    pub security_notice_days: i64,
}
