//! The starter interests offered after the questionnaire.

pub struct OnboardingConfig {
    /// Keys, each labelled by `interest.<key>` in the translation file.
    pub interests: Vec<String>,
}

impl OnboardingConfig {
    /// `list` is a comma-separated override of the built-in list.
    pub fn new(list: Option<String>) -> Self {
        let list = list.unwrap_or_else(|| "music,films,books,sport,travel,technology,food,games,art,nature".to_owned());

        Self {
            interests: list
                .split(',')
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }
}
