/// Who may sign up and on what terms. Read by the form and by the submission alike.
pub struct RegistrationConfig {
    pub open: bool,
    /// The operator's own words for why it is closed; a translated sentence stands otherwise.
    pub closed_reason: Option<String>,
    /// `None` when the rule is missing: registration is then unavailable rather than guessed.
    pub minimum_age: Option<u8>,
    /// The IANA time zone whose calendar day decides whether a birthday has been reached.
    pub age_timezone: String,
    /// Those born on 29 February count from 1 March in other years, or from 28 February.
    pub leap_day_is_march_first: bool,
    /// Whether news by email is offered at all.
    pub marketing: bool,
    /// Names the wording of that offer; a changed wording asks again.
    pub marketing_offer: String,
    /// How long the screen after sign-up keeps the masked address.
    pub receipt_minutes: i64,
}

impl Default for RegistrationConfig {
    fn default() -> Self {
        Self {
            open: true,
            closed_reason: None,
            minimum_age: Some(13),
            age_timezone: "Europe/Vilnius".to_owned(),
            leap_day_is_march_first: true,
            marketing: true,
            marketing_offer: "2026-12-31".to_owned(),
            receipt_minutes: 30,
        }
    }
}
