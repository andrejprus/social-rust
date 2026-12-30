//! The name people see, which is independent of the handle.

use laravel::db;
use laravel::model::update;
use laravel::str::Str;
use laravel::validation::{Field, RuleError, ValidationRule};
use unicode_normalization::UnicodeNormalization;

use crate::domain::discovery::index;
use crate::domain::{handles, profiles};
use crate::models::{NameOrder, User};

/// A name as it is stored: composed the same way however it was typed, without control characters
/// and without the marks that turn the direction of the text around it. Joiners stay, as some
/// scripts need them.
pub fn clean(name: &str) -> String {
    name.nfc()
        .filter(|c| {
            !(c.is_control()
                || matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'))
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// One name is enough; the surname may be empty.
pub fn display_name(first: &str, last: &str, order: NameOrder) -> String {
    match order {
        NameOrder::GivenFirst => User::full_name(first, last),
        NameOrder::FamilyFirst => User::full_name(last, first),
    }
}

/// A starting point for the Latin spelling, or `None` when the name is already Latin.
pub fn latin_suggestion(name: &str) -> Option<String> {
    let latin = name.ascii().trim().to_owned();
    (!name.is_ascii() && !latin.is_empty() && latin != name).then_some(latin)
}

/// Latin letters, with the marks names use.
pub fn is_latin(text: &str) -> bool {
    text.chars().all(|c| {
        c.is_ascii_alphabetic()
            || matches!(c, ' ' | '-' | '\'' | '.' | '\u{2019}')
            || (matches!(c, '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}') && c.is_alphabetic())
    })
}

pub struct Name {
    pub first: String,
    pub last: String,
    pub latin: Option<String>,
    pub pronunciation: Option<String>,
    pub order: NameOrder,
}

/// Stores the name of `user` and their profile's notes about it. `false` without a profile.
pub async fn save(user: &mut User, name: Name) -> laravel::Result<bool> {
    let id = user.id;
    let name = Name {
        first: clean(&name.first),
        last: clean(&name.last),
        ..name
    };
    db::transaction(async |_| {
        let Some(mut profile) = profiles::find(id).await? else {
            return Ok(false);
        };
        update!(user {
            first_name: &name.first,
            last_name: &name.last,
            name: display_name(&name.first, &name.last, name.order),
        })
        .await?;
        update!(profile {
            latin_name: name.latin.clone(),
            pronunciation: name.pronunciation.clone(),
            name_order: Some(name.order),
        })
        .await?;
        index::refresh(id).await?;

        Ok(true)
    })
    .await
}

/// Rejects a word that borrows look-alike letters from a second alphabet.
pub struct OneAlphabet;

impl ValidationRule for OneAlphabet {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if handles::mixes_alphabets(value) => {
                Err(field.reject(laravel::lang::get!("validation_rule.one_alphabet")))
            }
            _ => Ok(()),
        }
    }
}

pub struct LatinText;

impl ValidationRule for LatinText {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if !is_latin(value) => Err(field.reject(laravel::lang::get!("validation_rule.latin_text"))),
            _ => Ok(()),
        }
    }
}
