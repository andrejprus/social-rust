//! What a person changes about how they are told: the presets, single switches, the hours, the
//! rules about people and words, and the circle of work.

use std::collections::HashMap;

use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::preferences::{self, AUTHOR, Channels, KEYWORD, MUTE, NOTIFY, PRIORITY};
use super::settings::{self, Settings};
use super::{Topic, access};
use crate::domain::friends::PersonSummary;
use crate::domain::registration;
use crate::domain::shared::{self, Source};
use crate::models::{AlertContact, AlertRule, Notification, NotificationPreference, User};

pub const PRESETS: [&str; 3] = ["default", "inside", "replies_mentions"];
/// The most words one account watches for.
pub const MAX_KEYWORDS: u64 = 20;
const KEYWORD_LENGTH: std::ops::RangeInclusive<usize> = 2..=40;
/// So many of one topic in a week, hardly any read, is noise.
const NOISY: u64 = 20;
const WEEK_HOURS: i64 = 7 * 24;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicRow {
    pub topic: &'static str,
    /// Cannot be switched off.
    pub mandatory: bool,
    #[serde(flatten)]
    pub channels: Channels,
}

/// Every topic with the channels it takes now.
pub async fn matrix(user: &User) -> laravel::Result<Vec<TopicRow>> {
    let settings = settings::of(user.id).await?;
    let chosen = preferences::chosen(user.id).await?;

    Ok(Topic::ALL
        .into_iter()
        .map(|topic| {
            let mut channels = preferences::of_topic(&settings, &chosen, topic);
            // News by email is the consent given at registration, kept in one place.
            if topic == Topic::Marketing {
                channels.email = user.newsletter;
            }

            TopicRow {
                topic: topic.as_str(),
                mandatory: topic.mandatory(),
                channels,
            }
        })
        .collect())
}

/// Sets the channels of one topic. `false` for a topic that does not exist or cannot be changed.
pub async fn choose(user: &mut User, topic: &str, wanted: Channels) -> laravel::Result<bool> {
    let Some(topic) = Topic::parse(topic).filter(|topic| !topic.mandatory()) else {
        return Ok(false);
    };
    db::transaction(async |_| {
        let mut row = match NotificationPreference::first_where(
            NotificationPreference::user_id.eq(user.id) & NotificationPreference::topic.eq(topic.as_str()),
        )
        .await?
        {
            Some(row) => row,
            None => {
                create!(NotificationPreference {
                    user_id: user.id,
                    topic: topic.as_str(),
                    in_app: wanted.in_app,
                    email: wanted.email,
                    push_desktop: wanted.push_desktop,
                    push_mobile: wanted.push_mobile,
                })
                .await?
            }
        };
        update!(row {
            in_app: wanted.in_app,
            email: wanted.email,
            push_desktop: wanted.push_desktop,
            push_mobile: wanted.push_mobile,
        })
        .await?;
        if topic == Topic::Marketing && wanted.email != user.newsletter {
            update!(user {
                newsletter: wanted.email
            })
            .await?;
            if wanted.email {
                registration::record_newsletter(user.id).await?;
            } else {
                registration::newsletter::cancel(user.id).await?;
            }
        }

        Ok(())
    })
    .await?;

    Ok(true)
}

/// Starts again from a preset: single choices are dropped. The default one also restores the
/// hours and the rest, keeping the time zone and the rules.
pub async fn apply(user: u64, preset: &str) -> laravel::Result<bool> {
    let Some(preset) = PRESETS.into_iter().find(|known| *known == preset) else {
        return Ok(false);
    };
    db::transaction(async |_| {
        NotificationPreference::query()
            .filter(NotificationPreference::user_id.eq(user))
            .delete()
            .await?;
        let kept = settings::of(user).await?;
        let next = if preset == "default" {
            Settings {
                timezone: kept.timezone,
                ..Settings::default()
            }
        } else {
            Settings {
                preset: preset.to_owned(),
                ..kept
            }
        };

        // Asking for less ends the news by email too; no preset gives that consent back.
        if preset != "default" {
            registration::newsletter::cancel(user).await?;
        }
        if preset != "default"
            && let Some(mut account) = User::find(user).await?
            && account.newsletter
        {
            update!(account { newsletter: false }).await?;
        }

        settings::save(user, next).await
    })
    .await?;

    Ok(true)
}

#[derive(Debug, Serialize)]
pub struct Rule {
    pub id: u64,
    pub scope: String,
    /// The word, or the name of the person as far as it is still shown.
    pub label: Option<String>,
    pub effect: String,
}

pub async fn rules(user: u64) -> laravel::Result<Vec<Rule>> {
    let rows = AlertRule::query()
        .filter(AlertRule::user_id.eq(user))
        .order_by(AlertRule::id)
        .get()
        .await?;
    let mut found = Vec::new();
    for row in rows.into_iter() {
        let label = match row.target.parse::<u64>() {
            Ok(person) if row.scope == AUTHOR => access::actor(user, person).await?.map(|person| person.name),
            _ => Some(row.target.clone()),
        };
        found.push(Rule {
            id: row.id,
            scope: row.scope,
            label,
            effect: row.effect,
        });
    }

    Ok(found)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Done,
    /// No such scope or effect, a word of the wrong length, or nobody who can be named.
    Invalid,
    /// There is a rule about this already.
    Duplicate,
    TooMany,
}

pub async fn add_rule(user: u64, scope: &str, target: &str, effect: &str) -> laravel::Result<Added> {
    if ![MUTE, NOTIFY, PRIORITY].contains(&effect) {
        return Ok(Added::Invalid);
    }
    let target = target.trim().to_lowercase();
    match scope {
        KEYWORD if KEYWORD_LENGTH.contains(&target.chars().count()) => {}
        AUTHOR => {
            let person = target.parse::<u64>().ok().filter(|person| *person != user);
            let shown = match person {
                Some(person) => access::actor(user, person).await?.is_some(),
                None => false,
            };
            if !shown {
                return Ok(Added::Invalid);
            }
        }
        _ => return Ok(Added::Invalid),
    }
    if scope == KEYWORD {
        let held = AlertRule::query()
            .filter(AlertRule::user_id.eq(user) & AlertRule::scope.eq(KEYWORD))
            .count()
            .await?;
        if held >= MAX_KEYWORDS {
            return Ok(Added::TooMany);
        }
    }
    let stored = create!(AlertRule {
        user_id: user,
        scope: scope,
        target: target.as_str(),
        effect: effect,
    })
    .await;

    match stored {
        // A person has one rule, so a new wish about them replaces it.
        Err(error) if scope == AUTHOR && db::is_unique_violation(&error) => {
            let held = AlertRule::first_where(
                AlertRule::user_id.eq(user) & AlertRule::scope.eq(AUTHOR) & AlertRule::target.eq(target.as_str()),
            )
            .await?;
            if let Some(mut held) = held {
                update!(held { effect: effect }).await?;
            }

            Ok(Added::Done)
        }
        Err(error) if db::is_unique_violation(&error) => Ok(Added::Duplicate),
        other => other.map(|_| Added::Done),
    }
}

pub async fn remove_rule(user: u64, id: u64) -> laravel::Result<bool> {
    let row = AlertRule::query()
        .filter(AlertRule::id.eq(id) & AlertRule::user_id.eq(user))
        .first()
        .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    row.delete().await?;

    Ok(true)
}

#[derive(Debug, Serialize)]
pub struct Contact {
    pub id: u64,
    pub person: Option<PersonSummary>,
}

pub async fn contacts(user: u64) -> laravel::Result<Vec<Contact>> {
    let rows = AlertContact::query()
        .filter(AlertContact::user_id.eq(user))
        .order_by(AlertContact::id)
        .get()
        .await?;
    let mut found = Vec::new();
    for row in rows.into_iter() {
        found.push(Contact {
            id: row.id,
            person: access::actor(user, row.contact_id).await?,
        });
    }

    Ok(found)
}

/// Counts somebody as work. `false` for anybody the account is not shown.
pub async fn add_contact(user: u64, contact: u64) -> laravel::Result<bool> {
    if contact == user || access::actor(user, contact).await?.is_none() {
        return Ok(false);
    }
    let stored = create!(AlertContact {
        user_id: user,
        contact_id: contact,
        circle: "work",
    })
    .await;

    match stored {
        Err(error) if db::is_unique_violation(&error) => Ok(true),
        other => other.map(|_| true),
    }
}

pub async fn remove_contact(user: u64, id: u64) -> laravel::Result<bool> {
    let row = AlertContact::query()
        .filter(AlertContact::id.eq(id) & AlertContact::user_id.eq(user))
        .first()
        .await?;
    let Some(row) = row else {
        return Ok(false);
    };
    row.delete().await?;

    Ok(true)
}

/// A topic that arrives in quantity and is hardly read, worth offering to switch off. Not asked
/// again for a week after an answer.
pub async fn noisy(user: u64) -> laravel::Result<Option<&'static str>> {
    let now = laravel::now().timestamp();
    let since: Timestamp = now - WEEK_HOURS.hours();
    let settings = settings::of(user).await?;
    if settings.noise_dismissed_at.is_some_and(|at| at > since) {
        return Ok(None);
    }
    let rows = Notification::query()
        .filter(Notification::user_id.eq(user))
        .filter(Notification::occurred_at.gt(since))
        .filter(Notification::listed.eq(true))
        .limit(1000)
        .get()
        .await?;
    let mut counts: HashMap<String, (u64, u64)> = HashMap::new();
    for row in rows.iter() {
        let held = counts.entry(row.topic.clone()).or_default();
        held.0 += 1;
        held.1 += u64::from(row.read_at.is_some());
    }
    let chosen = preferences::chosen(user).await?;

    Ok(Topic::ALL
        .into_iter()
        .filter(|topic| !topic.mandatory())
        .find(|topic| {
            let Some((total, read)) = counts.get(topic.as_str()).copied() else {
                return false;
            };
            total >= NOISY && read * 10 < total && preferences::of_topic(&settings, &chosen, *topic).in_app
        })
        .map(Topic::as_str))
}

/// Answers the offer: with `mute` the topic leaves the list, otherwise it stays.
pub async fn answer_noise(user: &mut User, topic: &str, mute: bool) -> laravel::Result<bool> {
    let Some(topic) = Topic::parse(topic).filter(|topic| !topic.mandatory()) else {
        return Ok(false);
    };
    if mute {
        let held = settings::of(user.id).await?;
        let chosen = preferences::chosen(user.id).await?;
        let mut channels = preferences::of_topic(&held, &chosen, topic);
        channels.in_app = false;
        if topic == Topic::Marketing {
            channels.email = user.newsletter;
        }
        choose(user, topic.as_str(), channels).await?;
    }
    let mut held = settings::of(user.id).await?;
    held.noise_dismissed_at = Some(laravel::now().timestamp());
    settings::save(user.id, held).await?;
    shared::changed(Source::Inbox(user.id)).await?;

    Ok(true)
}
