//! Which ways out of the portal an alert may take. Both are off until sending is set up, so
//! that nothing is queued that would all leave at once later.

pub struct NotificationsConfig {
    pub mail: bool,
    pub push: bool,
}
