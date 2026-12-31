pub struct VerificationConfig {
    /// Age after which a never confirmed registration is counted by the cleanup report, and
    /// removed where an operator asks for that.
    pub purge_after_days: i64,
}
