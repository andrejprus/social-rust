//! Quoting lines of a post or of a reply. The words are always taken from the source by the
//! server: what the browser selected only says which of them are meant.

use std::ops::Range;

/// The longest quote kept, in characters.
pub const MAX_QUOTE: usize = 500;

/// The words with runs of spaces and line ends as one space, and where each stood.
fn normal(text: &str) -> (Vec<char>, Vec<usize>) {
    let mut out = Vec::new();
    let mut places = Vec::new();
    let mut space = true;
    for (at, character) in text.char_indices() {
        if character.is_whitespace() {
            if !space {
                out.push(' ');
                places.push(at);
            }
            space = true;
        } else {
            out.push(character);
            places.push(at);
            space = false;
        }
    }
    if out.last() == Some(&' ') {
        out.pop();
        places.pop();
    }

    (out, places)
}

/// The place of `wanted` in `source`, as the source writes it.
pub fn find<'a>(source: &'a str, wanted: &str) -> Option<&'a str> {
    range(source, wanted).map(|found| &source[found])
}

/// Where `wanted` stands in `source`.
pub fn range(source: &str, wanted: &str) -> Option<Range<usize>> {
    let (have, places) = normal(source);
    let (want, _) = normal(wanted);
    if want.is_empty() {
        return None;
    }
    let from = have.windows(want.len()).position(|window| window == want.as_slice())?;
    let start = places[from];
    let last = places[from + want.len() - 1];
    let end = last + source[last..].chars().next().map_or(0, char::len_utf8);

    Some(start..end)
}

/// Up to the end of the first sentence, or of the first line where that comes first.
pub fn first_sentence(text: &str) -> &str {
    let text = text.trim();
    let mut characters = text.char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        if character == '\n' {
            return text[..at].trim_end();
        }
        if matches!(character, '.' | '!' | '?' | '…') {
            let end = at + character.len_utf8();
            if characters.peek().is_none_or(|(_, next)| next.is_whitespace()) {
                return &text[..end];
            }
        }
    }

    text
}

/// What is kept of a chosen stretch: from the source, one sentence if asked, not too long.
pub fn take(source: &str, wanted: &str, short: bool) -> Option<String> {
    let found = find(source, wanted)?;
    let found = if short { first_sentence(found) } else { found };
    let mut kept: String = found.chars().take(MAX_QUOTE).collect();
    // A handle cut in half would no longer be known for one, so it goes whole.
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if found[kept.len()..].starts_with(part)
        && let Some(at) = kept.rfind('@')
        && kept[at + 1..].chars().all(part)
    {
        kept.truncate(at);
    }

    Some(kept.trim_end().to_owned())
}
