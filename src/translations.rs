//! Hands the browser the same language files the server translates with.

use std::collections::BTreeMap;
use std::time::UNIX_EPOCH;

use serde_json::Value;

/// The interface languages on offer, each code with its own name, from `lang/locales.json`.
/// Values stay plain text: the framework reads every JSON file of `lang` as translations and
/// does not start on an object that is not a set of plural forms.
pub fn locales() -> laravel::Result<BTreeMap<String, String>> {
    Ok(serde_json::from_slice(&std::fs::read("lang/locales.json")?)?)
}

/// `wanted` if it is one of the languages on offer, and `fallback` otherwise.
pub fn offered(wanted: &str, fallback: &str) -> laravel::Result<String> {
    Ok(if locales()?.contains_key(wanted) {
        wanted.to_owned()
    } else {
        fallback.to_owned()
    })
}

/// The strings of `locale`, with the fallback language filling any gap.
pub fn messages(locale: &str, fallback: &str) -> laravel::Result<BTreeMap<String, Value>> {
    let mut messages = read(fallback)?;

    if locale != fallback {
        messages.extend(
            read(locale)?
                .into_iter()
                .filter(|(_, value)| value.as_str() != Some("")),
        );
    }

    Ok(messages)
}

/// Names the strings of `locale` as they are on disk, so a browser that holds them is sent
/// them again only when a language file changed.
pub fn revision(locale: &str, fallback: &str) -> String {
    let written = |locale: &str| {
        std::fs::metadata(format!("lang/{locale}.json"))
            .and_then(|file| file.modified())
            .ok()
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_nanos())
    };

    format!("translations:{locale}:{}:{}", written(locale), written(fallback))
}

fn read(locale: &str) -> laravel::Result<BTreeMap<String, Value>> {
    match std::fs::read(format!("lang/{locale}.json")) {
        Ok(contents) => Ok(serde_json::from_slice(&contents)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error.into()),
    }
}

/// The reading direction of a locale, for the `dir` of the page.
pub fn direction(locale: &str) -> &'static str {
    match locale.split(['_', '-']).next() {
        Some("ar" | "fa" | "he" | "ur") => "rtl",
        _ => "ltr",
    }
}
