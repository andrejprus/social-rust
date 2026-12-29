//! Who may add an editorial note under any post they can read.

pub struct DiscussionsConfig {
    /// Email addresses of the editors; nobody unless named.
    pub editors: Vec<String>,
}

impl DiscussionsConfig {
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
