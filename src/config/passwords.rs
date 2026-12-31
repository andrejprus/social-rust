/// What is asked of a new password. A value that cannot be read is `None`: new passwords are then
/// refused until it is put right, while signing in goes on. Only the reveal time falls back to a
/// default.
pub struct PasswordsConfig {
    /// The fewest characters (Unicode scalar values).
    pub min_length: Option<usize>,
    /// The most characters.
    pub max_length: Option<usize>,
    /// The most UTF-8 bytes, which has to hold the most characters at four bytes each.
    pub max_bytes: Option<usize>,
    /// How long a revealed password stays readable on screen.
    pub reveal_seconds: Option<u32>,
}
