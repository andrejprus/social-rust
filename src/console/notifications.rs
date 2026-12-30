//! The sender of alerts, what gave up, and a test of the mail route.

use std::collections::BTreeMap;

use laravel::config::app::Environment;
use laravel::console::{Console, command};
use laravel::lang;
use laravel::mail::{self, Message};

use crate::config::accounts::AccountsConfig;
use crate::domain::notifications::delivery;
use crate::models::NotificationDelivery;

/// Send the alerts that are due.
#[command("notifications:deliver")]
async fn deliver(console: &mut Console) -> laravel::Result<()> {
    let asked = delivery::dispatch().await?;
    console.line(format!("{asked}"));

    Ok(())
}

/// Delete finished sendings older than they are kept.
#[command("notifications:prune")]
async fn prune(console: &mut Console) -> laravel::Result<()> {
    let pruned = delivery::prune().await?;
    console.line(format!("{pruned}"));

    Ok(())
}

/// List the sendings that gave up.
#[command("notifications:failed")]
async fn failed(console: &mut Console) -> laravel::Result<()> {
    let rows = NotificationDelivery::query()
        .filter(NotificationDelivery::state.eq("dead"))
        .order_by(NotificationDelivery::id.desc())
        .limit(100)
        .get()
        .await?;
    for row in rows.into_iter() {
        console.line(format!(
            "{} {} {} attempts={} {}",
            row.id,
            row.channel,
            row.error_kind.unwrap_or_default(),
            row.attempts,
            row.last_error.unwrap_or_default(),
        ));
    }

    Ok(())
}

/// Count sendings by channel and state, with the average seconds each took to leave.
#[command("notifications:report")]
async fn report(console: &mut Console) -> laravel::Result<()> {
    let rows = NotificationDelivery::query()
        .order_by(NotificationDelivery::id.desc())
        .limit(10_000)
        .get()
        .await?;
    let mut totals: BTreeMap<(String, String), (u64, u64, i64)> = BTreeMap::new();
    for row in rows.into_iter() {
        let held = totals.entry((row.channel, row.state)).or_default();
        held.0 += 1;
        if let Some(sent) = row.sent_at {
            held.1 += 1;
            held.2 += sent.as_second() - row.created_at.as_second();
        }
    }
    for ((channel, state), (count, sent, seconds)) in totals {
        let average = i64::try_from(sent)
            .ok()
            .filter(|sent| *sent > 0)
            .map_or(0, |sent| seconds / sent);
        console.line(format!("{channel} {state} {count} average_seconds={average}"));
    }

    Ok(())
}

/// Send one test mail. In production only to the operator's own address.
#[command("notifications:test")]
async fn test(email: String, console: &mut Console) -> laravel::Result<()> {
    let config = laravel::config();
    if !email.contains('@') {
        console.error("Give an email address.");
        return Ok(());
    }
    let operator = config.section::<AccountsConfig>().recovery_alert_email.clone();
    if config.app.env == Environment::Production && operator.as_deref() != Some(email.as_str()) {
        console.error("In production the test goes only to RECOVERY_ALERT_EMAIL.");
        return Ok(());
    }
    mail::to(email.as_str())
        .send(
            Message::new()
                .subject(lang::get!("mail.notification_test_subject"))
                .text(lang::get!("mail.notification_test_text")),
        )
        .await?;
    console.info("Sent.");

    Ok(())
}
