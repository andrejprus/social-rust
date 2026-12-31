//! Handing a confirmation letter to the mail server.

use laravel::config;
use laravel::lang;
use laravel::mail::{self, Mailable, Message};
use laravel::model::{create, update};
use laravel::queue::{Queueable, Refused, job};
use laravel::time::{Dates, Timestamp, ToSpan};
use laravel::view::{data, view};

use super::{Standing, VerificationAttempt, VerificationIssue, standing};
use crate::config::verification::VerificationConfig;
use crate::domain::legal;
use crate::domain::notifications::settings;
use crate::http::handlers::verification_link;
use crate::mail::smtp::{SENDING_ID, SendError};
use crate::models::User;
use crate::translations;

pub(super) use super::issue::{CANCELLED, FAILED, PENDING, REFUSED, RETRY, SENDING, SENT, UNKNOWN};

/// How long one worker holds a letter.
const CLAIM_MINUTES: i64 = 5;

/// The one domain the links of a letter lead to.
fn portal_domain() -> String {
    config()
        .app
        .url
        .split("//")
        .last()
        .unwrap_or_default()
        .trim_end_matches('/')
        .to_owned()
}

/// Who a confirmation letter comes from and where its link leads, for a reader looking for it.
#[derive(serde::Serialize)]
pub struct Sender {
    name: String,
    domain: String,
}

pub fn sender() -> Sender {
    let mail = config();
    let mail = mail.section::<laravel::config::mail::Mail>();

    Sender {
        name: mail.from.name().unwrap_or_default().to_owned(),
        domain: portal_domain(),
    }
}

/// Stops the letters of an account that no worker has taken up.
pub(super) async fn cancel_waiting(user_id: u64) -> laravel::Result<()> {
    update!(
        VerificationIssue::query()
            .filter(VerificationIssue::user_id.eq(user_id))
            .filter(VerificationIssue::state.is_in([PENDING, RETRY])) {
            state: CANCELLED.to_owned(),
            queued_at: None::<Timestamp>,
        }
    )
    .await?;

    Ok(())
}

/// Records how a try ended, unless a later try has taken the letter over meanwhile.
pub(super) async fn settle(id: u64, attempts: i64, state: &str, failure: Option<&str>) -> laravel::Result<()> {
    let waiting = state == RETRY;
    update!(
        VerificationIssue::query()
            .filter(VerificationIssue::id.eq(id))
            .filter(VerificationIssue::attempts.eq(attempts))
            .filter(VerificationIssue::state.is_in([PENDING, RETRY, SENDING])) {
            state: state.to_owned(),
            claimed_until: None::<Timestamp>,
            queued_at: waiting.then(|| laravel::now().timestamp()),
            failed_at: matches!(state, FAILED | REFUSED | UNKNOWN).then(|| laravel::now().timestamp()),
            failure: failure.map(str::to_owned),
        }
    )
    .await?;

    Ok(())
}

/// Notes what one try came to; never the server's words. A history that cannot be written
/// changes nothing about the letter.
async fn note(
    issue_id: u64,
    number: i64,
    category: &str,
    code: Option<u16>,
    attempted_at: Timestamp,
    retry_at: Option<Timestamp>,
) {
    if let Err(error) = record(issue_id, number, category, code, attempted_at, retry_at).await {
        tracing::warn!(issue_id, %error, "a try at a confirmation letter was not noted");
    }
}

async fn record(
    issue_id: u64,
    number: i64,
    category: &str,
    code: Option<u16>,
    attempted_at: Timestamp,
    retry_at: Option<Timestamp>,
) -> laravel::Result<()> {
    let seen = VerificationAttempt::query()
        .filter(VerificationAttempt::issue_id.eq(issue_id))
        .filter(VerificationAttempt::number.eq(number));
    if seen.first().await?.is_none() {
        create!(VerificationAttempt {
            issue_id: issue_id,
            number: number,
            category: category,
            code: code.map(i64::from),
            attempted_at: attempted_at,
            recorded_at: laravel::now().timestamp(),
            retry_at: retry_at,
        })
        .await?;
    }

    Ok(())
}

/// A worker that held a letter and never said what came of it: whether it left is not known.
pub(super) async fn give_up_unknown(issue: &VerificationIssue) -> laravel::Result<()> {
    note(
        issue.id,
        issue.attempts,
        UNKNOWN,
        None,
        issue.claimed_until.unwrap_or_else(|| laravel::now().timestamp()),
        None,
    )
    .await;

    settle(issue.id, issue.attempts, UNKNOWN, Some(UNKNOWN)).await
}

/// Every string of the letter, so that it goes out in one language throughout.
const LETTER: [&str; 12] = [
    "mail.verify_subject",
    "mail.verify_intro",
    "mail.verify_step",
    "mail.verify_button",
    "mail.verify_deadline",
    "mail.verify_minutes",
    "mail.verify_expired",
    "mail.verify_paste",
    "mail.verify_domain",
    "mail.verify_share",
    "mail.verify_ignore",
    "mail.verify_help",
];

const LETTER_TEXT: &str = "mail.verify-email-text";

pub struct VerifyEmailAddress {
    pub url: String,
    /// When the link stops working.
    pub expires_at: Timestamp,
    /// Whole minutes left to then when the letter was prepared.
    pub minutes: i64,
    /// The recipient's time zone, `UTC` where none was chosen.
    pub timezone: String,
    /// The same for every attempt at one letter, so that a repeat can be recognized.
    pub message_id: String,
}

impl VerifyEmailAddress {
    /// The end of the link's time in the recipient's zone, to the second.
    fn deadline(&self) -> String {
        match self.expires_at.in_tz(&self.timezone) {
            Ok(local) if self.timezone != "UTC" => format!(
                "{} (UTC{}, {})",
                local.strftime("%Y-%m-%d %H:%M:%S"),
                local.strftime("%:z"),
                self.timezone
            ),
            _ => self.expires_at.strftime("%Y-%m-%d %H:%M:%S UTC").to_string(),
        }
    }

    fn data(&self) -> impl laravel::view::IntoViewData {
        let domain = portal_domain();
        data! {
            url => self.url.clone(),
            deadline => self.deadline(),
            duration => lang::choice!(
                self.minutes,
                "mail.verify_minutes",
                "mail.verify_minutes",
                minutes = self.minutes
            ),
            domain => domain,
        }
    }
}

impl Mailable for VerifyEmailAddress {
    fn build(&self) -> laravel::Result<Message> {
        Ok(Message::new()
            .subject(lang::get!("mail.verify_subject"))
            .view(view("mail.verify-email", self.data()))
            .text(view(LETTER_TEXT, self.data()))
            .header(SENDING_ID, self.message_id.clone()))
    }
}

/// Made of the letter's own id, without repeating it.
fn message_id(issue: &VerificationIssue) -> String {
    let mark = &legal::checksum(&issue.public_id)[..32];
    let origin = config().app.url.clone();
    let host = origin.split("//").last().unwrap_or("localhost");
    let host = host.split(['/', ':']).next().unwrap_or("localhost");

    format!("<verify.{mark}@{host}>")
}

/// The link of a letter. It is signed for the address the portal is configured with: none is
/// made for an origin a request merely named, and none in clear text in production.
fn link(issue: &VerificationIssue, expires: Timestamp) -> laravel::Result<Option<String>> {
    let app = &config().app;
    let base = format!("{}/", app.url.trim_end_matches('/'));
    if app.env.is_production() && !base.starts_with("https://") {
        return Ok(None);
    }
    let url = laravel::url::temporary_signed_route(
        verification_link::entry,
        expires,
        (issue.public_id.clone(), issue.link_hash()),
    )?;

    Ok(url.starts_with(&base).then_some(url))
}

/// Holds no link: it is signed when the letter is sent, so none sits in the queue.
#[derive(Queueable)]
pub struct SendVerificationEmail {
    pub issue_id: u64,
}

#[job(tries = 3, backoff = [10.seconds(), 1.minutes()])]
impl SendVerificationEmail {
    async fn handle(self) -> laravel::Result<()> {
        let Some(issue) = VerificationIssue::find(self.issue_id).await? else {
            return Ok(());
        };
        let now = Timestamp::from_second(laravel::now().timestamp().as_second())?;
        match issue.state.as_str() {
            PENDING | RETRY => {}
            SENDING => {
                // Another worker holds it, or died holding it.
                if issue.claimed_until.is_none_or(|until| until <= now) {
                    give_up_unknown(&issue).await?;
                }
                return Ok(());
            }
            _ => return Ok(()),
        }
        let Some(user) = User::find(issue.user_id).await? else {
            return Ok(());
        };
        // A letter not prepared yet has no time to be out of.
        let standing = standing(&issue, &user)?;
        let fresh = standing == Standing::Expired && issue.expires_at.is_none();
        if standing != Standing::Open && !fresh {
            let (state, failure) = match standing {
                Standing::Expired => (FAILED, Some("expired")),
                _ => (CANCELLED, None),
            };
            return settle(issue.id, issue.attempts, state, failure).await;
        }
        // Fixed at the first try; later tries send the same link with the same end.
        let issued = issue.issued_at.unwrap_or(now);
        let expires = match issue.expires_at {
            Some(expires) => expires,
            None => {
                let full = issued + config().section::<VerificationConfig>().link_minutes.minutes();
                match user.pending_until {
                    Some(until) => full.min(Timestamp::from_second(until.as_second())?),
                    None => full,
                }
            }
        };
        if expires <= now {
            return settle(issue.id, issue.attempts, FAILED, Some("expired")).await;
        }
        // Everything the letter is made of comes first: what goes wrong here is a failed try of a
        // letter still waiting, not one that may have left.
        let Some(url) = link(&issue, expires)? else {
            tracing::error!(
                issue_id = issue.id,
                "no trusted address to make a confirmation link with"
            );
            return settle(issue.id, issue.attempts, FAILED, Some("configuration")).await;
        };

        let wanted = issue.locale.clone().unwrap_or_else(lang::locale);
        let fallback = &config().app.fallback_locale;
        let locale = match translations::has_all(&wanted, &LETTER)? {
            true => wanted,
            false => fallback.clone(),
        };
        let left = expires.as_second() - now.as_second();
        let letter = VerifyEmailAddress {
            url,
            expires_at: expires,
            minutes: left.div_euclid(60) + i64::from(left.rem_euclid(60) > 0),
            timezone: settings::of(user.id).await?.timezone,
            message_id: message_id(&issue),
        };
        // Nothing goes out half made: no string may be missing and no part may be empty.
        if !translations::has_all(&locale, &LETTER)?
            || view(LETTER_TEXT, letter.data())
                .render()?
                .into_string()
                .trim()
                .is_empty()
        {
            tracing::error!(issue_id = issue.id, "the confirmation letter is incomplete");
            return settle(issue.id, issue.attempts, FAILED, Some("template")).await;
        }
        let attempt = issue.attempts + 1;
        // Two workers that read the same count: only one of them moves it on.
        let claimed = update!(
            VerificationIssue::query()
                .filter(VerificationIssue::id.eq(issue.id))
                .filter(VerificationIssue::attempts.eq(issue.attempts))
                .filter(VerificationIssue::state.is_in([PENDING, RETRY])) {
                attempts: attempt,
                state: SENDING.to_owned(),
                claimed_until: Some(laravel::now().plus(CLAIM_MINUTES.minutes()).timestamp()),
                issued_at: Some(issued),
                expires_at: Some(expires),
            }
        )
        .await?;
        if claimed == 0 {
            return Ok(());
        }
        let sent = mail::to(&user).locale(locale).send(letter).await;
        match sent {
            Ok(sent) => {
                update!(
                    VerificationIssue::query()
                        .filter(VerificationIssue::id.eq(issue.id))
                        .filter(VerificationIssue::attempts.eq(attempt)) {
                        state: SENT.to_owned(),
                        provider_id: sent.id().map(str::to_owned),
                        claimed_until: None::<Timestamp>,
                        queued_at: None::<Timestamp>,
                        delivered_at: Some(laravel::now().timestamp()),
                        failed_at: None::<Timestamp>,
                        failure: None::<String>,
                    }
                )
                .await?;
                // Written after the state: a letter that left is not put in doubt by its history.
                note(issue.id, attempt, "accepted", None, now, None).await;

                Ok(())
            }
            // A refusal is final, and what may have left is not sent a second time on its own.
            // Neither is stored in the server's words.
            Err(error) => match error.downcast_ref::<SendError>() {
                Some(SendError::Permanent(code)) => {
                    note(issue.id, attempt, "refused", Some(*code), now, None).await;
                    settle(issue.id, attempt, REFUSED, Some("refused")).await
                }
                Some(SendError::Unknown) => {
                    note(issue.id, attempt, UNKNOWN, None, now, None).await;
                    settle(issue.id, attempt, UNKNOWN, Some(UNKNOWN)).await
                }
                _ if error.is::<Refused>() => {
                    note(issue.id, attempt, "refused", None, now, None).await;
                    settle(issue.id, attempt, REFUSED, Some("refused")).await
                }
                passing => {
                    let code = match passing {
                        Some(SendError::Temporary(code)) => Some(*code),
                        _ => None,
                    };
                    let pause = if attempt == 1 { 10.seconds() } else { 1.minutes() };
                    note(issue.id, attempt, "deferred", code, now, Some(now + pause)).await;
                    settle(issue.id, attempt, RETRY, Some("unavailable")).await?;
                    Err(error)
                }
            },
        }
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        // A letter still marked as being sent is left to the recovery, which calls it unknown.
        update!(
            VerificationIssue::query()
                .filter(VerificationIssue::id.eq(self.issue_id))
                .filter(VerificationIssue::state.is_in([PENDING, RETRY])) {
                state: FAILED.to_owned(),
                queued_at: None::<Timestamp>,
                claimed_until: None::<Timestamp>,
                failed_at: Some(laravel::now().timestamp()),
                failure: Some("unavailable".to_owned()),
            }
        )
        .await?;

        Ok(())
    }
}
