//! One sending of the sign-in form. The form is issued with a selector bound to the browser's
//! session, and each selector starts one check: a second delivery of it is told how the first
//! went, or that it is still being checked.

use laravel::cache;
use laravel::session::Session;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use crate::domain::keyed;

/// Where a browser's session keeps what ties its selectors to it.
const GUEST: &str = "login.guest";
/// How long a form that was opened can be sent.
const FORM_MINUTES: i64 = 120;
/// How long a sending that never came to an end holds its selector.
const CHECKING_SECONDS: i64 = 60;

/// How a sending ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Outcome {
    /// The pair was refused; why is not said.
    Refused,
    /// Too many tries from here or with this name.
    Throttled {
        seconds: u64,
    },
    /// The password was right and a second factor is asked for.
    Challenge,
    SignedIn {
        next: String,
    },
    /// Something of ours failed, so nothing was decided.
    Unavailable,
    /// An earlier delivery of this sending has not ended yet.
    Busy,
    /// The form is too old, belongs to another session or was changed after it was sent.
    Stale,
}

#[derive(Serialize, Deserialize)]
struct Record {
    /// What was sent, without the password, so that changed contents are told apart.
    sent: String,
    outcome: Option<Outcome>,
}

/// The right to run one check.
pub struct Ticket {
    key: Option<String>,
    sent: String,
    attempt: String,
}

pub enum Claim {
    Ours(Ticket),
    /// Nothing is to be checked: this is the answer.
    Settled(Outcome),
}

fn guest_token(session: &Session) -> String {
    session.get::<String>(GUEST).unwrap_or_else(|| {
        let token = laravel::str::random(40);
        session.put(GUEST, &token);
        token
    })
}

fn sign(token: &str, issued: i64, nonce: &str) -> laravel::Result<String> {
    keyed::hex(&format!("login-selector:{token}:{issued}:{nonce}"))
}

/// A selector for a form about to be shown. Nothing is stored until it is sent, so that several
/// open tabs do not undo each other.
pub fn selector(session: &Session) -> laravel::Result<String> {
    let issued = laravel::now().timestamp().as_second();
    let nonce = laravel::str::random(24);
    let mark = sign(&guest_token(session), issued, &nonce)?;

    Ok(format!("{issued}.{nonce}.{mark}"))
}

/// The mark of a selector this session was given and can still use.
fn accepted(session: &Session, selector: &str) -> laravel::Result<Option<String>> {
    let mut parts = selector.splitn(3, '.');
    let (Some(issued), Some(nonce), Some(mark)) = (parts.next(), parts.next(), parts.next()) else {
        return Ok(None);
    };
    let (Ok(issued), Some(token)) = (issued.parse::<i64>(), session.get::<String>(GUEST)) else {
        return Ok(None);
    };
    let age = laravel::now().timestamp().as_second() - issued;
    let ours = sign(&token, issued, nonce)? == mark;

    Ok((ours && (0..FORM_MINUTES * 60).contains(&age)).then(|| mark.to_owned()))
}

/// Takes the one check of a selector. A form sent without one, by a browser without scripts or
/// by another client, is a sending of its own.
pub async fn claim(session: &Session, selector: Option<&str>, sent: &str) -> laravel::Result<Claim> {
    let sent = keyed::hex(&format!("login-sent:{sent}"))?;
    let Some(selector) = selector else {
        let attempt = laravel::str::random(43);
        return Ok(Claim::Ours(Ticket {
            key: None,
            sent,
            attempt,
        }));
    };
    let Some(mark) = accepted(session, selector)? else {
        return Ok(Claim::Settled(Outcome::Stale));
    };
    let key = format!("login-attempt:{mark}");
    let checking = Record {
        sent: sent.clone(),
        outcome: None,
    };
    if cache::add(&key, checking, CHECKING_SECONDS.seconds()).await? {
        return Ok(Claim::Ours(Ticket {
            key: Some(key),
            sent,
            attempt: mark,
        }));
    }

    Ok(Claim::Settled(match cache::get::<Record>(&key).await? {
        Some(record) if record.sent != sent => Outcome::Stale,
        Some(Record {
            outcome: Some(outcome), ..
        }) => outcome,
        _ => Outcome::Busy,
    }))
}

impl Ticket {
    /// What this sending is known by. It stays with the selector, so that one selector lets in
    /// once even where its claim ran out.
    pub fn attempt(&self) -> &str {
        &self.attempt
    }

    /// Keeps the result for a second delivery. It cannot undo what was decided, so a failure to
    /// keep it is only noted.
    pub async fn finish(self, outcome: &Outcome) {
        let Some(key) = self.key else { return };
        let record = Record {
            sent: self.sent,
            outcome: Some(outcome.clone()),
        };
        if let Err(error) = cache::put(&key, record, FORM_MINUTES.minutes()).await {
            tracing::warn!(%error, "the result of a sign-in was not kept");
        }
    }

    /// Gives the selector back after a sending that decided nothing, so the same page can try
    /// again.
    pub async fn release(self) {
        let Some(key) = self.key else { return };
        if let Err(error) = cache::forget(&key).await {
            tracing::warn!(%error, "a sign-in selector was not given back");
        }
    }
}

/// Ends every selector this session was given.
pub fn forget(session: &Session) {
    session.forget(GUEST);
}
