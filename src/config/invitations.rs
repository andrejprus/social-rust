/// Limits of invitations. Sending them by mail stays off until it is switched on.
#[derive(Clone, Debug)]
pub struct InvitationsConfig {
    pub mail: bool,
    /// Mails one member may have sent in a day.
    pub daily_mail: u32,
    /// Invitation mails one address may get in a day, whoever sends them.
    pub daily_per_address: u32,
    /// Invitations of one member that may be open at once.
    pub open_limit: u64,
    /// The most people one code of a company domain lets in.
    pub domain_uses: i64,
}

impl Default for InvitationsConfig {
    fn default() -> Self {
        Self {
            mail: false,
            daily_mail: 20,
            daily_per_address: 2,
            open_limit: 50,
            domain_uses: 25,
        }
    }
}
