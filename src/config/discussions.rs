//! Who may add an editorial note under any post they can read.

pub struct DiscussionsConfig {
    /// Email addresses of the editors; nobody unless named.
    pub editors: Vec<String>,
}

impl DiscussionsConfig {
    pub fn new(editors: Option<&str>) -> Self {
        Self {
            editors: super::email_list(editors),
        }
    }
}
