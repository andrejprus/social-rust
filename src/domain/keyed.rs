//! Values derived from the application key, so that a code a mail carries is stored nowhere.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::domain::posts::audience;

pub fn digest(text: &str) -> laravel::Result<[u8; 32]> {
    let key = laravel::config().app.key.clone();
    let Some(key) = key.filter(|key| !key.is_empty()) else {
        laravel::abort!(500);
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key.as_bytes()) else {
        laravel::abort!(500);
    };
    mac.update(text.as_bytes());

    Ok(mac.finalize().into_bytes().into())
}

pub fn hex(text: &str) -> laravel::Result<String> {
    Ok(audience::hex(&digest(text)?))
}
