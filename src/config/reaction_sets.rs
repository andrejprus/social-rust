//! Who may design reaction sets and give them to posts.

pub struct ReactionSetsConfig {
    /// Email addresses of the designers; nobody unless named.
    pub editors: Vec<String>,
}

impl ReactionSetsConfig {
    pub fn new(editors: Option<&str>) -> Self {
        Self {
            editors: super::email_list(editors),
        }
    }
}
