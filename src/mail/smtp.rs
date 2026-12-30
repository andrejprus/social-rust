//! An SMTP transport, plain for a mail server on this machine or over TLS with a login for one
//! elsewhere. The framework ships no SMTP driver.

use laravel::mail::{Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

/// Why the server did not take a message, as far as it can be told. Only the reply code is
/// kept: a server's words may name the address.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum SendError {
    /// A 5xx reply: asking again changes nothing.
    #[error("smtp refused {0}")]
    Permanent(u16),
    /// A 4xx reply, or no connection at all: nothing was handed over.
    #[error("smtp deferred {0}")]
    Temporary(u16),
    /// Broken off under way: the message may or may not have arrived.
    #[error("smtp outcome unknown")]
    Unknown,
}

impl From<lettre::transport::smtp::Error> for SendError {
    fn from(error: lettre::transport::smtp::Error) -> Self {
        let code = error.status().map_or(0, u16::from);
        if error.is_permanent() {
            Self::Permanent(code)
        } else if error.is_transient() || error.to_string().starts_with("Connection error") {
            Self::Temporary(code)
        } else {
            Self::Unknown
        }
    }
}

pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    /// `tls` from the first byte, `starttls` to switch to it, or `none`.
    pub encryption: String,
    pub username: Option<String>,
    pub password: Option<String>,
}

pub struct SmtpTransport {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    /// Without encryption it is only fit for a mail server on this machine, and no login is sent.
    pub fn new(config: &SmtpConfig) -> laravel::Result<Self> {
        let host = config.host.as_str();
        let mut builder = match config.encryption.as_str() {
            "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(host)?,
            "starttls" => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)?,
            "none" if config.username.is_none() => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host),
            "none" => {
                return Err(laravel::Error::msg(
                    "SMTP_USERNAME needs SMTP_ENCRYPTION=tls or starttls",
                ));
            }
            _ => return Err(laravel::Error::msg("SMTP_ENCRYPTION must be none, starttls or tls")),
        };
        if let (Some(username), Some(password)) = (&config.username, &config.password) {
            builder = builder.credentials(Credentials::new(username.clone(), password.clone()));
        }

        Ok(Self {
            mailer: builder.port(config.port).build(),
        })
    }
}

/// Carries the `Message-ID` a sender chose: the framework keeps that header's own name to
/// itself, so the transport puts the value where it belongs.
pub const SENDING_ID: &str = "X-Sending-Id";

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let to: Vec<String> = email.to().iter().map(ToString::to_string).collect();
        let id = email
            .headers()
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(SENDING_ID))
            .map(|(_, value)| value.as_str());
        let message = compose_identified(
            &email.from().to_string(),
            &to,
            email.subject(),
            email.text(),
            email.html(),
            id,
        )?;
        let response = self.mailer.send(message).await.map_err(SendError::from)?;

        Ok(SentMessage::new(response.message().collect::<Vec<_>>().join(" ")))
    }
}

/// Builds the message as it goes over the wire. A mail carries only the bodies it has: an empty
/// HTML part would be what most mail programs show, as a blank message.
pub fn compose(
    from: &str,
    to: &[String],
    subject: &str,
    text: Option<&str>,
    html: Option<&str>,
) -> laravel::Result<Message> {
    compose_identified(from, to, subject, text, html, None)
}

/// `compose` with a `Message-ID` of the sender's choosing, so that a sending can be found again.
pub fn compose_identified(
    from: &str,
    to: &[String],
    subject: &str,
    text: Option<&str>,
    html: Option<&str>,
    id: Option<&str>,
) -> laravel::Result<Message> {
    let mut message = Message::builder().from(from.parse::<Mailbox>()?).subject(subject);
    if let Some(id) = id {
        message = message.message_id(Some(id.to_owned()));
    }
    for address in to {
        message = message.to(address.parse::<Mailbox>()?);
    }

    Ok(match (text, html) {
        (Some(text), Some(html)) => {
            message.multipart(MultiPart::alternative_plain_html(text.to_owned(), html.to_owned()))?
        }
        (None, Some(html)) => message.singlepart(SinglePart::html(html.to_owned()))?,
        (text, None) => message.singlepart(SinglePart::plain(text.unwrap_or_default().to_owned()))?,
    })
}
