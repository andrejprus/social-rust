//! What the bell of each demo account holds: unread, read, pinned, postponed and unavailable
//! events, chosen channels, rules, and finished deliveries. It records nothing through the
//! domain, so nothing is queued or mailed.

use laravel::db;
use laravel::model::{create, update};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

use super::Demo;
use crate::domain::notifications::push;
use crate::models::{
    AlertContact, AlertRule, Comment, Notification, NotificationDelivery, NotificationPreference, NotificationSetting,
    Post, PushSubscription, SecurityNotice, User,
};

struct Seeded {
    key: &'static str,
    kind: &'static str,
    topic: &'static str,
    source: (&'static str, u64),
    group: String,
    actor: Option<u64>,
    hours_ago: i64,
}

pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for number in 1..=demos.len() {
        let email = format!("user{number}@example.com");
        if let Some(user) = User::first_where(User::email.eq(email.as_str())).await? {
            ids.push(user.id);
        }
    }
    for (at, user) in ids.iter().copied().enumerate() {
        let other = ids[(at + 1) % ids.len()];
        let third = ids[(at + 2) % ids.len()];
        db::transaction(async |_| one(user, other, third).await).await?;
    }

    Ok(())
}

async fn one(user: u64, other: u64, third: u64) -> laravel::Result<()> {
    let notice = SecurityNotice::first_where(SecurityNotice::user_id.eq(user))
        .await?
        .map_or(0, |notice| notice.id);
    let post = Post::query()
        .filter(Post::author_id.eq(user))
        .order_by(Post::id)
        .first()
        .await?
        .map_or(u64::from(u32::MAX), |post| post.id);
    let comment = Comment::query()
        .filter(Comment::author_id.eq(Some(other)))
        .order_by(Comment::id)
        .first()
        .await?;
    let comment = comment.map_or((u64::from(u32::MAX), post), |comment| (comment.id, comment.post_id));
    let now = laravel::now().timestamp();
    let events = [
        Seeded {
            key: "sign-in",
            kind: "new_device",
            topic: "security",
            source: ("security_notice", notice),
            group: "security".to_owned(),
            actor: None,
            hours_ago: 2,
        },
        Seeded {
            key: "reply",
            kind: "reply",
            topic: "replies",
            source: ("comment", comment.0),
            group: format!("post:{}", comment.1),
            actor: Some(other),
            hours_ago: 5,
        },
        Seeded {
            key: "reaction",
            kind: "reaction",
            topic: "reactions",
            source: ("post", post),
            group: format!("post:{post}"),
            actor: Some(third),
            hours_ago: 27,
        },
        Seeded {
            key: "follower",
            kind: "new_follower",
            topic: "friends",
            source: ("person", third),
            group: "friends".to_owned(),
            actor: Some(third),
            hours_ago: 50,
        },
        Seeded {
            key: "friends",
            kind: "friend_accepted",
            topic: "friends",
            source: ("person", other),
            group: "friends".to_owned(),
            actor: Some(other),
            hours_ago: 75,
        },
        // Its post is gone.
        Seeded {
            key: "gone",
            kind: "post_mention",
            topic: "mentions",
            source: ("post", u64::from(u32::MAX)),
            group: "mentions".to_owned(),
            actor: Some(third),
            hours_ago: 100,
        },
    ];
    for event in events {
        let key = format!("seed:{}", event.key);
        let at = now - event.hours_ago.hours();
        let row = Notification::first_or_create(
            Notification::user_id.eq(user) & Notification::event_key.eq(key.as_str()),
            create!(Notification {
                user_id: user,
                event_key: key.clone(),
                kind: event.kind,
                topic: event.topic,
                priority: if event.topic == "security" { 2_i64 } else { 1_i64 },
                direct: matches!(event.topic, "replies" | "mentions"),
                reason: if event.topic == "security" {
                    "mandatory"
                } else {
                    "default"
                },
                listed: true,
                actor_id: event.actor,
                source_type: event.source.0,
                source_id: event.source.1,
                group_key: event.group.clone(),
                occurred_at: at,
                seen_at: (event.hours_ago > 20).then_some(at),
                read_at: (event.hours_ago > 40).then_some(at),
                pinned_at: (event.key == "friends").then_some(at),
                snoozed_until: (event.key == "follower").then(|| now + 48.hours()),
                deleted_at: (event.key == "gone" && user.is_multiple_of(2)).then_some(at),
                deadline_at: (event.key == "reply").then(|| now + 72.hours()),
            }),
        )
        .await?;
        delivery(user, row.id, event.key, at).await?;
    }
    browsers(user, now).await?;
    settings(user, other, third, now).await
}

/// Only finished deliveries: a sender must find nothing to send.
async fn delivery(user: u64, notification: u64, key: &str, at: Timestamp) -> laravel::Result<()> {
    let state = match key {
        "reply" => "delivered",
        "reaction" => "dead",
        "follower" => "cancelled",
        "friends" => "sent",
        _ => return Ok(()),
    };
    let left = matches!(state, "delivered" | "sent");
    let receipt = format!("seed-{notification}");
    // Seeded as waiting for another try by an earlier version, which a sender would take up.
    update!(
        NotificationDelivery::query()
            .filter(NotificationDelivery::receipt.eq(receipt.as_str()) & NotificationDelivery::state.eq("failed")) {
            state: "dead",
            error_kind: Some("permanent".to_owned()),
            last_error: Some("smtp 550".to_owned()),
        }
    )
    .await?;
    NotificationDelivery::first_or_create(
        NotificationDelivery::receipt.eq(receipt.as_str()),
        create!(NotificationDelivery {
            notification_id: notification,
            user_id: user,
            channel: "mail",
            target: "mail",
            state: state,
            priority: 1_i64,
            available_at: at,
            attempts: 1_i64,
            error_kind: (state == "dead").then(|| "permanent".to_owned()),
            last_error: (state == "dead").then(|| "smtp 550".to_owned()),
            provider_id: left.then(|| format!("<{receipt}@example.invalid>")),
            receipt: receipt.clone(),
            queued_at: Some(at),
            sent_at: left.then_some(at),
            confirmed_at: (state == "delivered").then_some(at),
            cancelled_at: (state == "cancelled").then_some(at),
        }),
    )
    .await?;

    Ok(())
}

/// A browser in use and one its push service gave up, at an address that is never called, with
/// random keys. What was pushed to the first is finished.
async fn browsers(user: u64, now: Timestamp) -> laravel::Result<()> {
    for (class, browser, vibration, expired) in [
        ("desktop", "firefox", "none", false),
        ("mobile", "chrome", "double", true),
    ] {
        let endpoint = format!("https://push.example.invalid/demo/{user}/{class}");
        let endpoint_hash = push::hash(&endpoint);
        PushSubscription::first_or_create(
            PushSubscription::endpoint_hash.eq(endpoint_hash.as_str()),
            create!(PushSubscription {
                user_id: user,
                endpoint_hash: endpoint_hash.clone(),
                endpoint: endpoint.clone(),
                p256dh: laravel::str::random(87),
                auth: laravel::str::random(22),
                device: format!("demodevice{class}{user}"),
                device_class: class,
                browser: browser,
                vibration: vibration,
                last_active_at: now - 3.hours(),
                last_success_at: Some(now - 5.hours()),
                expired_at: expired.then(|| now - 1.hour()),
            }),
        )
        .await?;
    }
    let endpoint_hash = push::hash(&format!("https://push.example.invalid/demo/{user}/desktop"));
    let subscription = PushSubscription::first_where(PushSubscription::endpoint_hash.eq(endpoint_hash.as_str())).await?;
    let notification = Notification::first_where(
        Notification::user_id.eq(user) & Notification::event_key.eq("seed:reply"),
    )
    .await?;
    let (Some(subscription), Some(notification)) = (subscription, notification) else {
        return Ok(());
    };
    let receipt = format!("seed-push-{}", notification.id);
    let at = notification.occurred_at;
    NotificationDelivery::first_or_create(
        NotificationDelivery::receipt.eq(receipt.as_str()),
        create!(NotificationDelivery {
            notification_id: notification.id,
            user_id: user,
            channel: "push",
            target: subscription.id.to_string(),
            state: "delivered",
            priority: 1_i64,
            available_at: at,
            attempts: 1_i64,
            provider_id: Some(format!("demo-{receipt}")),
            receipt: receipt.clone(),
            queued_at: Some(at),
            sent_at: Some(at),
            confirmed_at: Some(at),
        }),
    )
    .await?;

    Ok(())
}

async fn settings(user: u64, other: u64, third: u64, now: Timestamp) -> laravel::Result<()> {
    let past: Date = "2026-01-05".parse()?;
    NotificationSetting::first_or_create(
        NotificationSetting::user_id.eq(user),
        create!(NotificationSetting {
            user_id: user,
            preset: "default",
            reply_scope: "thread",
            priority_circle: "close",
            hourly_limit: 10_i64,
            timezone: "Europe/Vilnius",
            quiet_enabled: true,
            quiet_start: 1320_i64,
            quiet_end: 420_i64,
            weekend_quiet_start: 1380_i64,
            weekend_quiet_end: 540_i64,
            work_enabled: false,
            work_start: 540_i64,
            work_end: 1020_i64,
            work_quiet_start: 1140_i64,
            work_quiet_end: 480_i64,
            close_bypasses_quiet: true,
            active_only: false,
            vacation_until: Some(past),
            noise_dismissed_at: Some(now),
        }),
    )
    .await?;
    for (topic, email) in [("replies", true), ("reactions", false)] {
        NotificationPreference::first_or_create(
            NotificationPreference::user_id.eq(user) & NotificationPreference::topic.eq(topic),
            create!(NotificationPreference {
                user_id: user,
                topic: topic,
                in_app: true,
                email: email,
                push_desktop: false,
                push_mobile: email,
            }),
        )
        .await?;
    }
    for (scope, target, effect) in [
        ("author", third.to_string(), "priority"),
        ("keyword", "coffee".to_owned(), "notify"),
    ] {
        AlertRule::first_or_create(
            AlertRule::user_id.eq(user) & AlertRule::scope.eq(scope) & AlertRule::target.eq(target.as_str()),
            create!(AlertRule {
                user_id: user,
                scope: scope,
                target: target.clone(),
                effect: effect,
            }),
        )
        .await?;
    }
    AlertContact::first_or_create(
        AlertContact::user_id.eq(user) & AlertContact::contact_id.eq(other),
        create!(AlertContact {
            user_id: user,
            contact_id: other,
            circle: "work",
        }),
    )
    .await?;

    Ok(())
}
