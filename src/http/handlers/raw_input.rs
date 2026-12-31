//! What was sent, before anything trimmed it or kept only one of two values with one name.

use std::fmt;

use laravel::prelude::*;
use serde::de::{Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;

/// The top-level fields of the body in the order sent, a repeated name included. A value that
/// is not text is `None`.
pub fn fields(request: &Request) -> Vec<(String, Option<String>)> {
    let Some(body) = request.content() else {
        return Vec::new();
    };
    if body.trim_ascii_start().starts_with(b"{") {
        return serde_json::Deserializer::from_slice(body)
            .deserialize_map(Pairs)
            .unwrap_or_default();
    }

    form_urlencoded::parse(body)
        .map(|(name, value)| (name.into_owned(), Some(value.into_owned())))
        .collect()
}

struct Pairs;

impl<'de> Visitor<'de> for Pairs {
    type Value = Vec<(String, Option<String>)>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut pairs = Vec::new();
        while let Some(name) = map.next_key::<String>()? {
            match map.next_value::<Value>() {
                Ok(Value::String(value)) => pairs.push((name, Some(value))),
                Ok(_) => pairs.push((name, None)),
                Err(_) => {
                    map.next_value::<IgnoredAny>()?;
                    pairs.push((name, None));
                }
            }
        }

        Ok(pairs)
    }
}
