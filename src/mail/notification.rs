//! The mail about an event. It names nobody and quotes nothing: the link shows it to whoever
//! may read it.

use laravel::mail::{Mailable, Message};
use laravel::view::{data, view};
use laravel::{lang, url};

use crate::mail::smtp::SENDING_ID;
use crate::models::Notification;

#[derive(Clone, Debug)]
pub struct NotificationEmail {
    pub subject: String,
    pub line: String,
    pub url: String,
    pub message_id: String,
}

impl NotificationEmail {
    pub fn about(row: &Notification, message_id: String) -> Self {
        let line = lang::get!(&format!("mail.notification_{}", row.topic));

        Self {
            subject: line.clone(),
            line,
            url: url::to(&format!("/notifications/{}/open", row.id)),
            message_id,
        }
    }

    /// One mail for everything that was held back together.
    pub fn summary(count: usize, message_id: String) -> Self {
        let line = lang::get!("mail.notification_summary", count = count);

        Self {
            subject: line.clone(),
            line,
            url: url::to("/notifications?status=new"),
            message_id,
        }
    }
}

impl Mailable for NotificationEmail {
    fn build(&self) -> laravel::Result<Message> {
        let settings = url::to("/settings/notifications");

        Ok(Message::new()
            .subject(self.subject.clone())
            .view(view(
                "mail.notification",
                data! { line => self.line.clone(), url => self.url.clone(), settings },
            ))
            .header(SENDING_ID, self.message_id.clone()))
    }
}
