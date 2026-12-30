//! What a person is told of. The module that changes something records the event inside its
//! own transaction, once per recipient. No words of the source are stored: the list reads them
//! again with the reader's rights.

pub mod access;
pub mod decide;
pub mod delivery;
pub mod inbox;
pub mod kinds;
pub mod manage;
pub mod preferences;
pub mod push;
pub mod schedule;
pub mod settings;
pub mod transport;

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::Timestamp;

pub use kinds::{Kind, Topic};

use crate::domain::shared::{self, Source};
use crate::domain::{blocking, friends};
use crate::models::{AlertContact, Notification, NotificationDelivery};

pub use delivery::{MAIL, PUSH, WAITING};

/// What an event points at; its words and its address are read from there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    Notice(u64),
    Account(u64),
    Dispute(u64),
    Person(u64),
    FriendRequest(u64),
    Introduction(u64),
    Follow(u64),
    Post(u64),
    Comment(u64),
    Promotion(u64),
}

impl About {
    pub fn parts(self) -> (&'static str, u64) {
        match self {
            Self::Notice(id) => ("security_notice", id),
            Self::Account(id) => ("account", id),
            Self::Dispute(id) => ("handle_dispute", id),
            Self::Person(id) => ("person", id),
            Self::FriendRequest(id) => ("friend_request", id),
            Self::Introduction(id) => ("introduction", id),
            Self::Follow(id) => ("follow", id),
            Self::Post(id) => ("post", id),
            Self::Comment(id) => ("comment", id),
            Self::Promotion(id) => ("promotion", id),
        }
    }
}

/// One event for one recipient.
#[derive(Debug)]
pub struct Event<'a> {
    pub to: u64,
    pub kind: Kind,
    /// Who caused it. Blocks, quiet restrictions and rules about people ask this.
    pub by: Option<u64>,
    /// Whether the recipient is told who. A reply without a name stays without one.
    pub named: bool,
    /// The same key for the same recipient is the same event.
    pub key: String,
    pub about: About,
    pub group: String,
    pub deadline: Option<Timestamp>,
    /// The words of the source as the recipient may read them, for their keyword rules.
    pub text: Option<&'a str>,
}

impl<'a> Event<'a> {
    pub fn new(to: u64, kind: Kind, key: String, about: About) -> Self {
        Self {
            to,
            kind,
            by: None,
            named: true,
            key,
            about,
            group: kind.topic().as_str().to_owned(),
            deadline: None,
            text: None,
        }
    }

    pub fn by(mut self, actor: u64) -> Self {
        self.by = Some(actor);
        self
    }

    /// Groups it with the other events of one post.
    pub fn on_post(mut self, post: u64) -> Self {
        self.group = format!("post:{post}");
        self
    }

    pub fn until(mut self, deadline: Timestamp) -> Self {
        self.deadline = Some(deadline);
        self
    }

    pub fn reading(mut self, text: &'a str) -> Self {
        self.text = Some(text);
        self
    }
}

/// Stores the event for its recipient, once. Nothing for oneself, across a block or from
/// somebody quieted, and nothing no channel wants. Call it inside the transaction of the change
/// it tells of; `false` when nothing new was stored.
pub async fn record(event: Event<'_>) -> laravel::Result<bool> {
    let topic = event.kind.topic();
    if let Some(by) = event.by {
        if by == event.to && !topic.mandatory() {
            return Ok(false);
        }
        if blocking::between(event.to, by).await? || blocking::quieted(event.to, by).await? {
            return Ok(false);
        }
    }
    if Notification::query()
        .filter(Notification::user_id.eq(event.to))
        .filter(Notification::event_key.eq(event.key.as_str()))
        .exists()
        .await?
    {
        return Ok(false);
    }
    let settings = settings::of(event.to).await?;
    let told = event.by.filter(|_| event.named);
    let decision = preferences::decide(event.to, &settings, topic, told, event.text).await?;
    if !decision.channels.any() {
        return Ok(false);
    }
    // From who is named: a raised priority or a send time would give away an unsigned writer.
    let who = match told {
        Some(by) => schedule::Who {
            close: friends::is_close(event.to, by).await?,
            work: is_work(event.to, by).await?,
        },
        None => schedule::Who::default(),
    };
    let favoured = match settings.priority_circle.as_str() {
        "close" => who.close,
        "work" => who.work,
        _ => false,
    };
    let priority = if decision.raised || favoured {
        2
    } else {
        event.kind.priority()
    };
    let now: Timestamp = laravel::now().timestamp();
    let (source, source_id) = event.about.parts();
    let stored = create!(Notification {
        user_id: event.to,
        event_key: event.key,
        kind: event.kind.name(),
        topic: topic.as_str(),
        priority: priority,
        direct: event.kind.direct(),
        reason: decision.reason,
        listed: decision.channels.in_app,
        actor_id: told,
        source_type: source,
        source_id: source_id,
        group_key: event.group,
        occurred_at: now,
        deadline_at: event.deadline,
    })
    .await;
    let row = match stored {
        // Told twice at once.
        Err(error) if db::is_unique_violation(&error) => return Ok(false),
        other => other?,
    };
    delivery::plan(&row, event.kind, decision.channels, &settings, who).await?;
    shared::changed(Source::Inbox(row.user_id)).await?;

    Ok(true)
}

pub async fn is_work(user: u64, contact: u64) -> laravel::Result<bool> {
    AlertContact::query()
        .filter(AlertContact::user_id.eq(user))
        .filter(AlertContact::contact_id.eq(contact))
        .exists()
        .await
}

/// A notice about the safety of an account, for its list. Its mails are sent elsewhere.
pub async fn security(user: u64, kind: Kind, key: String, about: About) -> laravel::Result<()> {
    record(Event::new(user, kind, key, about)).await?;

    Ok(())
}

async fn cancel_waiting(of: db::Builder) -> laravel::Result<()> {
    update!(
        NotificationDelivery::query()
            .filter(col("notification_deliveries.notification_id").is_in(of))
            .filter(col("notification_deliveries.state").is_in(WAITING)) {
            state: "cancelled",
            cancelled_at: Some(laravel::now().timestamp()),
        }
    )
    .await?;

    Ok(())
}

/// Ends what has not left yet about a source that is gone. The event stays in the list and
/// says that its source is no longer there.
pub async fn source_removed(about: About) -> laravel::Result<()> {
    let (source, id) = about.parts();
    let told = db::table("notifications")
        .select(["id"])
        .filter(col("notifications.source_type").eq(source) & col("notifications.source_id").eq(id));

    cancel_waiting(told).await
}

/// Ends what has not left yet between two people, when one blocks the other.
pub async fn cancel_between(one: u64, other: u64) -> laravel::Result<()> {
    let from = |to: u64, by: u64| col("notifications.user_id").eq(to) & col("notifications.actor_id").eq(by);
    let told = db::table("notifications")
        .select(["id"])
        .filter(from(one, other) | from(other, one));

    cancel_waiting(told).await
}
