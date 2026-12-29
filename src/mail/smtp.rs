//! A plain SMTP transport for a local mail server. The framework ships no SMTP driver.

use laravel::mail::{Email, SentMessage, Transport};
use lettre::message::{Mailbox, MultiPart};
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
        let mut message = Message::builder()
            .from(email.from().to_string().parse::<Mailbox>()?)
            .subject(email.subject());

        for address in email.to() {
            message = message.to(address.to_string().parse::<Mailbox>()?);
        }

        let body = MultiPart::alternative_plain_html(
            email.text().unwrap_or_default().to_owned(),
            email.html().unwrap_or_default().to_owned(),
        );
        let response = self.mailer.send(message.multipart(body)?).await?;

        Ok(SentMessage::new(response.message().collect::<Vec<_>>().join(" ")))
    }
}
