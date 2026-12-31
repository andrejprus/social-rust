//! What the visitor who sent the sign-up form is shown afterwards: the masked address they typed,
//! and nothing about any account.

use laravel::db;
use laravel::model::{create, model};
use laravel::session::Session;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

use crate::config::registration::RegistrationConfig;
use crate::domain::legal;

const SHOWN: &str = "registration.receipt";
const GUEST: &str = "registration.guest";
/// The longest key a form may name itself by.
pub const ATTEMPT_BYTES: usize = 64;

#[derive(Serialize, Deserialize)]
struct Receipt {
    mask: String,
    expires_at: i64,
}

#[model]
pub struct RegistrationAttempt {
    pub id: u64,
    pub guest_hash: String,
    pub attempt: String,
    pub mask: String,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// `a***@e***.org`. The number of stars says nothing about the length of what they hide.
pub fn receipt_mask(address: &str) -> String {
    let Some((local, domain)) = address.rsplit_once('@') else {
        return "***".to_owned();
    };
    let mut letters = local.graphemes(true);
    let local = match (letters.next(), letters.next(), letters.next()) {
        (Some(first), Some(_), Some(_)) => format!("{first}***"),
        _ => "***".to_owned(),
    };
    let labels: Vec<&str> = domain.split('.').collect();
    let plain =
        |label: &str| !label.is_empty() && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    let domain = match labels.as_slice() {
        [first, .., last]
            if first.len() > 1
                && plain(first)
                && plain(last)
                && !first.starts_with("xn--")
                && last.bytes().all(|byte| byte.is_ascii_alphabetic()) =>
        {
            format!("{}***.{last}", &first[..1])
        }
        _ => "***".to_owned(),
    };

    format!("{local}@{domain}")
}

fn expiry() -> Timestamp {
    let config = laravel::config();
    let minutes = config.section::<RegistrationConfig>().receipt_minutes;

    laravel::now().plus(minutes.minutes()).timestamp()
}

/// The newest sending of this browser replaces what an earlier one showed.
pub fn keep(session: &Session, mask: &str) {
    session.put(
        SHOWN,
        Receipt {
            mask: mask.to_owned(),
            expires_at: expiry().as_second(),
        },
    );
}

pub fn shown(session: &Session) -> Option<String> {
    let receipt = session.get::<Receipt>(SHOWN)?;
    if receipt.expires_at <= laravel::now().timestamp().as_second() {
        session.forget(SHOWN);
        return None;
    }

    Some(receipt.mask)
}

/// For a change of identity in this browser.
pub fn forget(session: &Session) {
    session.forget(SHOWN);
    session.forget(GUEST);
}

/// What ties the attempts of one browser together, made when the form is first opened.
pub fn guest_hash(session: &Session) -> String {
    let token = session.get::<String>(GUEST).unwrap_or_else(|| {
        let token = laravel::str::random(40);
        session.put(GUEST, &token);
        token
    });

    legal::checksum(&token)
}

/// The waiting screen of an attempt this browser already sent. Another browser naming the same
/// key finds nothing.
pub async fn replayed(guest_hash: &str, attempt: &str) -> laravel::Result<Option<String>> {
    Ok(RegistrationAttempt::query()
        .filter(RegistrationAttempt::guest_hash.eq(guest_hash))
        .filter(RegistrationAttempt::attempt.eq(attempt))
        .filter(RegistrationAttempt::expires_at.gt(Timestamp::from(laravel::now())))
        .first()
        .await?
        .map(|row| row.mask.clone()))
}

/// Notes that an attempt ended. In the transaction of the account it made, where it made one.
pub async fn remember(guest_hash: &str, attempt: &str, mask: &str) -> laravel::Result<()> {
    if replayed(guest_hash, attempt).await?.is_some() {
        return Ok(());
    }
    let noted = create!(RegistrationAttempt {
        guest_hash: guest_hash,
        attempt: attempt,
        mask: mask,
        expires_at: expiry(),
    })
    .await;

    match noted {
        // Two sendings of one key at once: one note is enough.
        Err(error) if !db::is_unique_violation(&error) => Err(error),
        _ => Ok(()),
    }
}

pub async fn prune() -> laravel::Result<u64> {
    RegistrationAttempt::query()
        .filter(RegistrationAttempt::expires_at.lt(Timestamp::from(laravel::now())))
        .delete()
        .await
}
