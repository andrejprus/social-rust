//! One way of folding words, used by whatever stores them and whatever searches them.

use laravel::str::Str;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The longest word that is kept or looked for.
const MAX_WORD: usize = 40;

/// Lowercase, without accents, and with single spaces between the words.
pub fn fold(text: &str) -> String {
    let plain: String = text
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();

    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words of `text` as they are written and as they read in Latin letters, without
/// repeats. Storing both lets either spelling find the other.
pub fn words(text: &str) -> Vec<String> {
    let latin = text.ascii();
    let mut found: Vec<String> = Vec::new();
    for word in fold(text).split(' ').chain(fold(&latin).split(' ')) {
        let word: String = word.chars().take(MAX_WORD).collect();
        if !word.is_empty() && !found.contains(&word) {
            found.push(word);
        }
    }

    found
}
