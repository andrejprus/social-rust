//! The one name a person signs up with, and what counts as something to read in it.

use icu_properties::props::{DefaultIgnorableCodePoint, GeneralCategory};
use icu_properties::{CodePointMapData, CodePointSetData};
use laravel::validation::{Field, RuleError, ValidationRule};

/// How long a name may be, in characters, as on every form that edits one.
pub const NAME_CHARACTERS: usize = 100;

/// A name as its owner typed it, without the White_Space around it. Nothing else is rewritten:
/// no normalisation, no change of case, the same code points are stored and shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayName(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Required,
    LineBreak,
    Invisible,
    /// A control character or an override of the direction of the text around the name.
    Control,
    TooLong,
}

impl NameError {
    pub fn message(self) -> String {
        match self {
            Self::Required => laravel::lang::get!("registration.name_required"),
            Self::LineBreak => laravel::lang::get!("registration.name_line_break"),
            Self::Invisible => laravel::lang::get!("registration.name_invisible"),
            Self::Control => laravel::lang::get!("registration.name_control"),
            Self::TooLong => laravel::lang::get!("validation_rule.too_long", max = NAME_CHARACTERS),
        }
    }
}

impl DisplayName {
    /// Validation skips most rules for a value of white space only, so this refuses it itself.
    pub fn parse(typed: &str) -> Result<Self, NameError> {
        // `char::is_whitespace` is the Unicode property White_Space.
        let name = typed.trim();
        if name.is_empty() {
            return Err(NameError::Required);
        }
        if name.chars().any(is_line_break) {
            return Err(NameError::LineBreak);
        }
        if !has_visible_content(name) {
            return Err(NameError::Invisible);
        }
        if name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        {
            return Err(NameError::Control);
        }
        if name.chars().count() > NAME_CHARACTERS {
            return Err(NameError::TooLong);
        }

        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_line_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// Whether there is at least one character to see. Spaces, ignorable code points, controls,
/// format characters, the blank Braille pattern and combining marks with nothing to sit on do
/// not count.
pub fn has_visible_content(value: &str) -> bool {
    let ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    let category = CodePointMapData::<GeneralCategory>::new();

    value.chars().any(|c| {
        c != '\u{2800}'
            && !c.is_whitespace()
            && !ignorable.contains(c)
            && !matches!(
                category.get(c),
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::NonspacingMark
                    | GeneralCategory::SpacingMark
                    | GeneralCategory::EnclosingMark
                    | GeneralCategory::Unassigned
                    | GeneralCategory::Surrogate
                    | GeneralCategory::PrivateUse
                    | GeneralCategory::SpaceSeparator
                    | GeneralCategory::LineSeparator
                    | GeneralCategory::ParagraphSeparator
            )
    })
}

/// The rule of the sign-up form's name field, also for a field left out.
pub struct DisplayNameRule;

impl ValidationRule for DisplayNameRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let typed = field.value.and_then(|value| value.as_str()).unwrap_or_default();
        match DisplayName::parse(typed) {
            Ok(_) => Ok(()),
            Err(error) => Err(field.reject(error.message())),
        }
    }
}
