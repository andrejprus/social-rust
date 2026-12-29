//! Which modules of the portal are switched off.

pub struct NavigationConfig {
    /// Module keys that are neither listed nor reachable.
    pub disabled: Vec<String>,
}

impl NavigationConfig {
    /// `list` is a comma-separated list of module keys, such as `games,dating`.
    pub fn new(list: Option<&str>) -> Self {
        Self {
            disabled: list
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }
}
