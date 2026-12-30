//! The codes of credential mails: typed or pasted by hand, long enough that guessing is hopeless.

use crate::domain::keyed;

/// No 0, O, 1, I or L, which are read for one another.
const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
const LENGTH: usize = 10;

pub fn of(subject: &str) -> laravel::Result<String> {
    Ok(keyed::digest(subject)?
        .iter()
        .take(LENGTH)
        .map(|byte| char::from(ALPHABET[usize::from(*byte) % ALPHABET.len()]))
        .collect())
}

/// Whether what was typed is the code, ignoring case, spaces and dashes. It takes as long for a
/// near miss as for a far one.
pub fn matches(typed: &str, code: &str) -> bool {
    let typed: Vec<u8> = typed
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace() && *byte != b'-')
        .map(|byte| byte.to_ascii_uppercase())
        .collect();

    typed.len() == code.len()
        && typed
            .iter()
            .zip(code.bytes())
            .fold(0, |different, (a, b)| different | (a ^ b))
            == 0
}
