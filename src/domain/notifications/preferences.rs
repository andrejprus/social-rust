//! Which channels one event takes for one reader, and the rule that decided it. From the
//! strongest: service notices, a muted author or word, a rule that asks for it, the topic set
//! by hand, the preset.

use serde::{Deserialize, Serialize};

use super::kinds::Topic;
use super::settings::Settings;
use crate::models::Notification;
use crate::models::{AlertRule, NotificationPreference};

pub const AUTHOR: &str = "author";
pub const KEYWORD: &str = "keyword";
pub const MUTE: &str = "mute";
pub const NOTIFY: &str = "notify";
pub const PRIORITY: &str = "priority";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Channels {
    pub in_app: bool,
    pub email: bool,
    pub push_desktop: bool,
    pub push_mobile: bool,
}

impl Channels {
    const ALL: Self = Self {
        in_app: true,
        email: true,
        push_desktop: true,
        push_mobile: true,
    };
    const INSIDE: Self = Self {
        in_app: true,
        email: false,
        push_desktop: false,
        push_mobile: false,
    };

    pub fn any(self) -> bool {
        self.in_app || self.email || self.push_desktop || self.push_mobile
    }
}

/// What a preset gives a topic.
pub fn preset(name: &str, topic: Topic) -> Channels {
    if topic.mandatory() {
        return Channels::INSIDE;
    }
    match name {
        "inside" => Channels::INSIDE,
        "replies_mentions" => match topic {
            Topic::Replies | Topic::Mentions => Channels::ALL,
            _ => Channels::default(),
        },
        _ => Channels {
            push_desktop: topic.direct(),
            push_mobile: topic.direct(),
            ..Channels::INSIDE
        },
    }
}

pub async fn chosen(user: u64) -> laravel::Result<Vec<NotificationPreference>> {
    Ok(NotificationPreference::query()
        .filter(NotificationPreference::user_id.eq(user))
        .get()
        .await?
        .into_iter()
        .collect())
}

/// The channels of a topic for this account, from its own choice or its preset.
pub fn of_topic(settings: &Settings, chosen: &[NotificationPreference], topic: Topic) -> Channels {
    if topic.mandatory() {
        return Channels::INSIDE;
    }
    chosen.iter().find(|row| row.topic == topic.as_str()).map_or_else(
        || preset(&settings.preset, topic),
        |row| Channels {
            in_app: row.in_app,
            email: row.email,
            push_desktop: row.push_desktop,
            push_mobile: row.push_mobile,
        },
    )
}

#[derive(Debug)]
pub struct Decision {
    pub channels: Channels,
    /// A rule raised it.
    pub raised: bool,
    /// The words of `notification.reason_<reason>`.
    pub reason: &'static str,
}

/// Whether the rule speaks about this author or these words.
fn matches(rule: &AlertRule, by: Option<u64>, text: &str) -> bool {
    match rule.scope.as_str() {
        AUTHOR => by.is_some_and(|by| rule.target == by.to_string()),
        KEYWORD => text.contains(&rule.target.to_lowercase()),
        _ => false,
    }
}

/// `by` is whoever caused it, as far as the reader is told. `text` is what the reader may
/// read of its source.
pub async fn decide(
    user: u64,
    settings: &Settings,
    topic: Topic,
    by: Option<u64>,
    text: Option<&str>,
) -> laravel::Result<Decision> {
    let decided = |channels, raised, reason| {
        Ok(Decision {
            channels,
            raised,
            reason,
        })
    };
    if topic.mandatory() {
        return decided(Channels::INSIDE, false, "mandatory");
    }
    let rules = AlertRule::query().filter(AlertRule::user_id.eq(user)).get().await?;
    let text = text.unwrap_or_default().to_lowercase();
    let matching: Vec<&AlertRule> = rules.iter().filter(|rule| matches(rule, by, &text)).collect();
    if matching.iter().any(|rule| rule.effect == MUTE) {
        return decided(Channels::default(), false, "muted");
    }
    if let Some(rule) = matching.first() {
        let reason = if rule.scope == AUTHOR {
            "author_rule"
        } else {
            "keyword_rule"
        };

        let raised = matching.iter().any(|rule| rule.effect == PRIORITY);

        return decided(Channels::ALL, raised, reason);
    }
    let chosen = chosen(user).await?;
    let reason = match () {
        () if chosen.iter().any(|row| row.topic == topic.as_str()) => "topic_choice",
        () if settings.preset != "default" => "preset",
        () => "default",
    };

    decided(of_topic(settings, &chosen, topic), false, reason)
}

/// The channels an event already stored may still take, asked when it is about to leave. `text`
/// is what the reader may read of its source now, which is only its first words: an event a
/// watched word let through stays wanted while a watched word is left.
pub async fn still_wanted(
    user: u64,
    settings: &Settings,
    row: &Notification,
    text: Option<&str>,
) -> laravel::Result<Channels> {
    let Some(topic) = Topic::parse(&row.topic) else {
        return Ok(Channels::default());
    };
    let decision = decide(user, settings, topic, row.actor_id, text).await?;
    if row.reason == "keyword_rule" && decision.reason != "muted" {
        let watched = AlertRule::query()
            .filter(AlertRule::user_id.eq(user) & AlertRule::scope.eq(KEYWORD) & AlertRule::effect.ne(MUTE))
            .exists()
            .await?;
        if watched {
            return Ok(Channels::ALL);
        }
    }

    Ok(decision.channels)
}
