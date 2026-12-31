pub struct VerificationConfig {
    /// How long a confirmation link works, from when its letter is first prepared.
    pub link_minutes: i64,
    /// How long the page opened from a letter may be used to confirm.
    pub preview_minutes: i64,
    /// The pause between two letters to one account.
    pub resend_seconds: i64,
    /// How many letters an account may be sent within `window_minutes`.
    pub window_letters: u32,
    pub window_minutes: i64,
    /// How long a new registration may take to confirm. None: it has no deadline, and no
    /// account is ever due for removal.
    pub pending_days: Option<i64>,
    /// Age after which a never confirmed registration without a deadline is counted by the
    /// cleanup report. Nothing is removed for it.
    pub purge_after_days: i64,
}
