//! Hands the browser the same language files the server translates with.

use std::collections::BTreeMap;

use serde_json::Value;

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
