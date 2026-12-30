//! Who may design reaction sets and give them to posts.

pub struct ReactionSetsConfig {
    /// Email addresses of the designers; nobody unless named.
    pub editors: Vec<String>,
}

impl ReactionSetsConfig {
    pub fn new(editors: Option<&str>) -> Self {
        Self {
            editors: editors
                .unwrap_or_default()
                .split(',')
                .map(|email| email.trim().to_lowercase())
                .filter(|email| !email.is_empty())
                .collect(),
        }
    }
}
