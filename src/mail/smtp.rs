//! A plain SMTP transport for a local mail server. The framework ships no SMTP driver.

use laravel::mail::{Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart, SinglePart};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
}

pub struct SmtpTransport {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    /// Connects without TLS, so it is only fit for a mail server on this machine.
    pub fn new(config: &SmtpConfig) -> Self {
        let mailer = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(config.host.as_str())
            .port(config.port)
            .build();

        Self { mailer }
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let to: Vec<String> = email.to().iter().map(ToString::to_string).collect();
        let message = compose(
            &email.from().to_string(),
            &to,
            email.subject(),
            email.text(),
            email.html(),
        )?;
        let response = self.mailer.send(message).await?;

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
    let mut message = Message::builder().from(from.parse::<Mailbox>()?).subject(subject);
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
