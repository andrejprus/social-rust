//! Who of the demo accounts shows their online status, to whom and in which hours. Nobody is
//! seeded as online: that comes only from a browser that is there.

use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::domain::{circles, presence, privacy::lists};
use crate::models::{PresenceExclusion, PresenceSetting, User};

/// Audience, status set by hand with its reason, time zone and whether hours are kept.
type Row = (
    &'static str,
    Option<(&'static str, Option<&'static str>)>,
    &'static str,
    bool,
);

const ROWS: [Row; 10] = [
    ("friends", None, "Europe/Vilnius", true),
    ("friends", Some(("busy", Some("meeting"))), "Europe/London", false),
    ("members", None, "Europe/Berlin", false),
    ("friends", Some(("away", Some("lunch"))), "America/New_York", true),
    ("circles", None, "Europe/Vilnius", false),
    ("members", Some(("online", None)), "Asia/Tokyo", false),
    ("friends", Some(("invisible", None)), "Europe/Paris", false),
    ("only_me", None, "America/Chicago", false),
    ("friends", Some(("away", Some("vacation"))), "Australia/Sydney", true),
    ("members", None, "Europe/Vilnius", true),
];

pub(super) async fn demo() -> laravel::Result<()> {
    let mut users = Vec::new();
    for number in 1..=10 {
        let email = format!("user{number}@example.com");
        if let Some(user) = User::first_where(User::email.eq(&email)).await? {
            users.push(user);
        }
    }
    let now = laravel::now().timestamp();
    for (at, (user, (audience, manual, zone, scheduled))) in users.iter().zip(ROWS).enumerate() {
        let mut row = PresenceSetting::first_or_create(
            PresenceSetting::user_id.eq(user.id),
            create!(PresenceSetting {
                user_id: user.id,
                audience: audience,
                schedule_days: 31,
                schedule_from: 540,
                schedule_to: 1080,
                timezone: zone,
            }),
        )
        .await?;
        update!(row {
            audience: audience,
            manual: manual.map(|(status, _)| status.to_owned()),
            manual_reason: manual.and_then(|(_, reason)| reason).map(str::to_owned),
            manual_until: manual.map(|_| now + (24 * 7).hours()),
            schedule_enabled: scheduled,
            schedule_days: if at % 2 == 0 { 31 } else { 63 },
            schedule_from: 480 + (at as i64 % 3) * 60,
            schedule_to: 1020 + (at as i64 % 4) * 60,
            timezone: zone,
        })
        .await?;
        if audience == "circles"
            && let Some(circle) = circles::of(user.id).await?.first()
        {
            lists::set_allowed(user.id, presence::SUBJECT, &[circle.id]).await?;
        }
    }
    for (one, other) in [(0, 8), (2, 5)] {
        if let (Some(one), Some(other)) = (users.get(one), users.get(other)) {
            PresenceExclusion::first_or_create(
                PresenceExclusion::user_id.eq(one.id) & PresenceExclusion::excluded_id.eq(other.id),
                create!(PresenceExclusion {
                    user_id: one.id,
                    excluded_id: other.id,
                }),
            )
            .await?;
        }
    }

    Ok(())
}
