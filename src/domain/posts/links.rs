//! Addresses written in a post: which of them are web addresses and what they are.

use laravel::http::client::reqwest::Url;

use super::content::{self, Block, MarkKind};

const MAX_URL: usize = 2000;

/// The addresses written out in a text. A closing bracket belongs to one only as far as it
/// closes a bracket opened inside it, so `(see https://a.example/b_(c))` keeps `b_(c)`.
pub fn extract(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find("http").map(|at| at + from) {
        let rest = &lower[at..];
        if !rest.starts_with("http://") && !rest.starts_with("https://") {
            from = at + 4;
            continue;
        }
        let end = text[at..]
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"'))
            .map_or(text.len(), |length| at + length);
        let url = trimmed(&text[at..end]);
        if !url.is_empty() {
            found.push(url);
        }
        from = end;
    }

    found
}

/// Without the punctuation of the sentence around the address.
fn trimmed(mut url: &str) -> &str {
    loop {
        let Some(last) = url.chars().next_back() else {
            return url;
        };
        let open = match last {
            ')' => '(',
            ']' => '[',
            '}' => '{',
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_' | '~' | '»' | '”' | '’' => {
                url = &url[..url.len() - last.len_utf8()];
                continue;
            }
            _ => return url,
        };
        if url.matches(last).count() <= url.matches(open).count() {
            return url;
        }
        url = &url[..url.len() - 1];
    }
}

/// The address as it is stored, if it is one a card can be made of: on the web, without a name
/// and password in it.
pub fn web(url: &str) -> Option<Url> {
    let url = Url::parse(url.trim()).ok()?;
    let plain = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= MAX_URL;

    plain.then_some(url)
}

/// The address without the tags that follow who clicked; unchanged if it has none.
pub fn without_tracking(url: &str) -> String {
    let (rest, hash) = url.split_at(url.find('#').unwrap_or(url.len()));
    let Some((path, query)) = rest.split_once('?') else {
        return url.to_owned();
    };
    let tracking = |pair: &&str| {
        let name = pair.split('=').next().unwrap_or_default().to_ascii_lowercase();
        name.starts_with("utm_") || name == "fbclid" || name == "gclid"
    };
    let kept: Vec<&str> = query.split('&').filter(|pair| !tracking(pair)).collect();
    if kept.len() == query.split('&').count() {
        return url.to_owned();
    }
    let query = if kept.is_empty() {
        String::new()
    } else {
        format!("?{}", kept.join("&"))
    };

    format!("{path}{query}{hash}")
}

/// The address as the post writes it now, if it still names the one a card was made for.
pub fn named(blocks: &[Block], address: &str) -> Option<String> {
    let found = of(blocks);
    if found.iter().any(|url| url == address) {
        return Some(address.to_owned());
    }
    let plain = without_tracking(address);

    found.into_iter().find(|url| without_tracking(url) == plain)
}

/// Every web address of a post, links of words and written ones, in reading order.
pub fn of(blocks: &[Block]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (text, marks) in content::marked(blocks) {
        let written = extract(text).into_iter();
        let linked = marks
            .iter()
            .filter(|mark| mark.kind == MarkKind::Link)
            .filter_map(|mark| mark.href.as_deref());
        for url in written.chain(linked).filter_map(web) {
            let url = url.to_string();
            if !found.contains(&url) {
                found.push(url);
            }
        }
    }

    found
}
