//! The outbox: what leaves the portal about an event, over which channel and when. A row holds
//! no words and no address. Everything is asked again at the moment of sending, and SQLite
//! decides who sends: a row is claimed before it leaves, so it never leaves twice.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::queue::{Queueable, job};
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use laravel::{mail, str};
use serde::Serialize;

use super::preferences::{self, Channels};
use super::schedule::{self, Who};
use super::settings::{self, Settings};
use super::transport::{self, Response};
use super::{Kind, Topic, access, inbox, is_work, push};
use crate::config::notifications::NotificationsConfig;
use crate::domain::scroll::Scrolled;
use crate::domain::{accounts, blocking, friends, shared};
use crate::mail::notification::NotificationEmail;
use crate::mail::smtp::SendError;
use crate::models::{Notification, NotificationDelivery, PushSubscription, User};

pub const MAIL: &str = "mail";
pub const PUSH: &str = "push";
/// These have not left yet: `failed` ones wait to be tried again.
pub const WAITING: [&str; 3] = ["pending", "deferred", "failed"];
/// Nothing more happens to these.
const FINISHED: [&str; 5] = ["sent", "delivered", "merged", "cancelled", "dead"];
pub const STATES: [&str; 9] = [
    "pending",
    "deferred",
    "failed",
    "sending",
    "sent",
    "delivered",
    "merged",
    "cancelled",
    "dead",
];
/// Minutes before each further try.
pub const RETRY_MINUTES: [i64; 5] = [1, 5, 30, 120, 720];
/// A row under way this long has lost its sender.
const STUCK_MINUTES: i64 = 15;
/// A row asked for and not taken by then is asked for again.
const REQUEUE_MINUTES: i64 = 10;
/// The most held alerts one summary takes.
const SUMMARY_MOST: u64 = 100;
/// Longer than one sending takes.
const SENDING_SECONDS: i64 = 120;
/// An error is kept as a code, never as the words of a server, which may name an address.
const ERROR_LENGTH: usize = 250;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn config() -> NotificationsConfig {
    laravel::config().section::<NotificationsConfig>().clone()
}

/// Sends what is due. Asked for after every new event and by the schedule every minute.
#[derive(Queueable)]
pub struct DispatchDeliveries;

#[job(tries = 1)]
impl DispatchDeliveries {
    async fn handle(self) -> laravel::Result<()> {
        dispatch().await?;

        Ok(())
    }
}

/// One sending. The row carries everything, so the job holds only its number.
#[derive(Queueable)]
pub struct DeliverNotification {
    pub delivery_id: u64,
}

#[job(tries = 1)]
impl DeliverNotification {
    async fn handle(self) -> laravel::Result<()> {
        deliver(self.delivery_id).await
    }
}

/// A push asked for to see that one arrives.
#[derive(Queueable)]
pub struct SendTestPush {
    pub subscription_id: u64,
}

#[job(tries = 1)]
impl SendTestPush {
    async fn handle(self) -> laravel::Result<()> {
        let Some(mut subscription) = PushSubscription::find(self.subscription_id).await? else {
            return Ok(());
        };
        let active = config().push_active() && subscription.expired_at.is_none();
        if !active || !push::allowed_endpoint(&subscription.endpoint) {
            return Ok(());
        }
        match transport::send(&subscription, &push::trial(&subscription.vibration)).await? {
            Response::Accepted(_) => {
                update!(subscription {
                    last_success_at: Some(now())
                })
                .await?
            }
            Response::Gone => {
                update!(subscription {
                    expired_at: Some(now())
                })
                .await?
            }
            Response::Temporary(status) | Response::Refused(status) => {
                tracing::warn!(subscription = subscription.id, status, "test push not taken");
            }
        }

        Ok(())
    }
}

/// Writes the row of one channel and target once. `false` where there is one already.
async fn queue(row: &Notification, channel: &str, target: &str, available: Timestamp) -> laravel::Result<bool> {
    let held = NotificationDelivery::query()
        .filter(NotificationDelivery::notification_id.eq(row.id))
        .filter(NotificationDelivery::channel.eq(channel) & NotificationDelivery::target.eq(target))
        .exists()
        .await?;
    if held {
        return Ok(false);
    }
    let stored = create!(NotificationDelivery {
        notification_id: row.id,
        user_id: row.user_id,
        channel: channel,
        target: target,
        state: if available > now() { "deferred" } else { "pending" },
        priority: row.priority,
        available_at: available,
        attempts: 0_i64,
        receipt: str::random(40),
    })
    .await;

    match stored {
        Err(error) if db::is_unique_violation(&error) => Ok(false),
        other => other.map(|_| true),
    }
}

/// Writes what is to leave about a new event, inside the transaction that records it. The
/// sender is asked after the commit.
pub async fn plan(
    row: &Notification,
    kind: Kind,
    channels: Channels,
    settings: &Settings,
    who: Who,
) -> laravel::Result<()> {
    let config = config();
    let at = now();
    let available = schedule::next_allowed(settings, at, who);
    let mut queued = false;
    if config.mail && channels.email && kind.mailed() {
        queued |= queue(row, MAIL, MAIL, available).await?;
    }
    if config.push_active() && kind.pushed() {
        for subscription in push::targets(row.user_id, channels, settings.active_only).await? {
            queued |= queue(row, PUSH, &subscription.id.to_string(), available).await?;
        }
    }
    if queued && available <= at {
        DispatchDeliveries.dispatch().await?;
    }

    Ok(())
}

/// Asks for every due row, the most urgent first, no more than a batch of each channel.
/// Returns how many were asked for. A lost job is found here again.
pub async fn dispatch() -> laravel::Result<u64> {
    let asked = shared::alone("notification-dispatch", SENDING_SECONDS, || async {
        recover_stuck().await?;
        let config = config();
        let mut asked = 0;
        for (channel, batch) in [(MAIL, config.mail_batch), (PUSH, config.push_batch)] {
            let stale = now() - REQUEUE_MINUTES.minutes();
            let due = NotificationDelivery::query()
                .filter(NotificationDelivery::channel.eq(channel))
                .filter(col("notification_deliveries.state").is_in(WAITING))
                .filter(col("notification_deliveries.available_at").le(now()))
                .filter(
                    col("notification_deliveries.queued_at").is_null()
                        | col("notification_deliveries.queued_at").lt(stale),
                )
                .order_by(NotificationDelivery::priority.desc())
                .order_by(NotificationDelivery::available_at)
                .order_by(NotificationDelivery::id)
                .limit(batch)
                .get()
                .await?;
            for mut row in due.into_iter() {
                update!(row { queued_at: Some(now()) }).await?;
                DeliverNotification { delivery_id: row.id }.dispatch().await?;
                asked += 1;
            }
        }

        Ok(asked)
    })
    .await?;

    Ok(asked.unwrap_or_default())
}

/// A sender that stopped half way: a mail may have gone, so it is never sent again; a push is,
/// as its tag makes the browser show it once.
async fn recover_stuck() -> laravel::Result<()> {
    let stuck = |channel: &str| {
        col("notification_deliveries.channel").eq(channel)
            & col("notification_deliveries.state").eq("sending")
            & col("notification_deliveries.updated_at").lt(now() - STUCK_MINUTES.minutes())
    };
    update!(
        NotificationDelivery::query().filter(stuck(MAIL)) {
            state: "dead",
            error_kind: Some("unknown".to_owned()),
        }
    )
    .await?;
    update!(
        NotificationDelivery::query().filter(stuck(PUSH)) {
            state: "pending",
            queued_at: None::<Timestamp>,
        }
    )
    .await?;

    Ok(())
}

fn is_due(row: &NotificationDelivery) -> bool {
    WAITING.contains(&row.state.as_str()) && row.available_at <= now()
}

/// Sends one row, if it is still wanted and its time has come.
pub async fn deliver(id: u64) -> laravel::Result<()> {
    let Some(row) = NotificationDelivery::find(id).await?.filter(is_due) else {
        return Ok(());
    };

    // One at a time per account, so that the limit of an hour and a summary are exact.
    shared::in_turn(&format!("deliver:{}", row.user_id), SENDING_SECONDS, || attempt(id)).await
}

/// Takes a due row for this sender. `None` where another has it or it is no longer due.
async fn claim(id: u64) -> laravel::Result<Option<NotificationDelivery>> {
    let taken = update!(
        NotificationDelivery::query()
            .filter(NotificationDelivery::id.eq(id))
            .filter(col("notification_deliveries.state").is_in(WAITING))
            .filter(col("notification_deliveries.available_at").le(now())) {
            state: "sending",
        }
    )
    .await?;
    if taken == 0 {
        return Ok(None);
    }

    NotificationDelivery::find(id).await
}

/// What a row may still do.
struct Ready {
    notification: Notification,
    user: User,
    subscription: Option<PushSubscription>,
}

enum Verdict {
    Drop,
    /// Not now. `held` rows are told together once their time comes.
    Wait {
        until: Timestamp,
        held: bool,
    },
    Send(Box<Ready>),
}

async fn who(user: u64, actor: Option<u64>) -> laravel::Result<Who> {
    Ok(match actor {
        Some(actor) => Who {
            close: friends::is_close(user, actor).await?,
            work: is_work(user, actor).await?,
        },
        None => Who::default(),
    })
}

/// Until when the limit of an hour holds, if it does. Every browser and mail of one event
/// counts as one alert.
async fn over_limit(row: &NotificationDelivery, limit: i64) -> laravel::Result<Option<Timestamp>> {
    let sent = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(row.user_id))
        .filter(col("notification_deliveries.sent_at").gt(now() - 1.hour()))
        .filter(col("notification_deliveries.state").is_in(["sent", "delivered"]))
        .filter(NotificationDelivery::notification_id.ne(row.notification_id))
        .order_by(NotificationDelivery::sent_at)
        .limit(1000)
        .get()
        .await?;
    let first = sent.iter().find_map(|sent| sent.sent_at);
    let alerts: HashSet<u64> = sent.iter().map(|sent| sent.notification_id).collect();
    let full = i64::try_from(alerts.len()).is_ok_and(|alerts| alerts >= limit);

    Ok(first.filter(|_| full).map(|first| first + 1.hour()))
}

/// Everything that can have changed since the event: whether it still matters, whether the
/// reader still wants it here, and whether now is a time for it.
async fn judge(row: &NotificationDelivery) -> laravel::Result<Verdict> {
    let config = config();
    let on = match row.channel.as_str() {
        MAIL => config.mail,
        _ => config.push_active(),
    };
    let Some(notification) = Notification::find(row.notification_id).await? else {
        return Ok(Verdict::Drop);
    };
    let at = now();
    let over = notification.read_at.is_some()
        || notification.deleted_at.is_some()
        || notification.deadline_at.is_some_and(|end| end <= at);
    if !on || over {
        return Ok(Verdict::Drop);
    }
    let Some(user) = User::find(row.user_id).await? else {
        return Ok(Verdict::Drop);
    };
    if !accounts::is_visible(&user) || user.frozen().is_some() || user.email_verified_at.is_none() {
        return Ok(Verdict::Drop);
    }
    if let Some(actor) = notification.actor_id
        && (blocking::between(user.id, actor).await? || blocking::quieted(user.id, actor).await?)
    {
        return Ok(Verdict::Drop);
    }
    // The right to the source, asked with the reader's own.
    let Some(shown) = access::resolve(user.id, &notification).await? else {
        return Ok(Verdict::Drop);
    };
    let answered = inbox::answerable(&notification.kind)
        && shown
            .standing
            .is_some_and(|standing| standing != access::Standing::Open);
    if answered {
        return Ok(Verdict::Drop);
    }
    let settings = settings::of(user.id).await?;
    let channels = preferences::still_wanted(user.id, &settings, &notification, shown.snippet.as_deref()).await?;
    let kind = Kind::parse(&notification.kind);
    let subscription = match row.channel.as_str() {
        MAIL => {
            let news = notification.topic != Topic::Marketing.as_str() || user.newsletter;
            if !channels.email || !news || !kind.is_some_and(Kind::mailed) {
                return Ok(Verdict::Drop);
            }
            None
        }
        _ => {
            let taken = push::targets(user.id, channels, settings.active_only)
                .await?
                .into_iter()
                .find(|subscription| subscription.id.to_string() == row.target);
            match taken.filter(|_| kind.is_some_and(Kind::pushed)) {
                Some(subscription) => Some(subscription),
                None => return Ok(Verdict::Drop),
            }
        }
    };
    if let Some(until) = notification.snoozed_until.filter(|until| *until > at) {
        return Ok(Verdict::Wait { until, held: false });
    }
    let allowed = schedule::next_allowed(&settings, at, who(user.id, notification.actor_id).await?);
    if allowed > at {
        return Ok(Verdict::Wait {
            until: allowed,
            held: true,
        });
    }
    if let Some(until) = over_limit(row, settings.hourly_limit).await? {
        return Ok(Verdict::Wait { until, held: true });
    }

    Ok(Verdict::Send(Box::new(Ready {
        notification,
        user,
        subscription,
    })))
}

async fn cancel(mut row: NotificationDelivery) -> laravel::Result<()> {
    update!(row {
        state: "cancelled",
        cancelled_at: Some(now()),
        queued_at: None::<Timestamp>,
    })
    .await
}

async fn wait(mut row: NotificationDelivery, until: Timestamp, state: &str) -> laravel::Result<()> {
    update!(row {
        state: state,
        available_at: until,
        queued_at: None::<Timestamp>,
    })
    .await
}

/// The alerts held back with this one that may leave now, taken for this sending.
async fn held_with(row: &NotificationDelivery) -> laravel::Result<Vec<NotificationDelivery>> {
    let others = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(row.user_id))
        .filter(NotificationDelivery::channel.eq(row.channel.as_str()))
        .filter(NotificationDelivery::target.eq(row.target.as_str()))
        .filter(NotificationDelivery::state.eq("deferred"))
        .filter(NotificationDelivery::attempts.eq(0_i64))
        .filter(col("notification_deliveries.priority").lt(2_i64))
        .filter(col("notification_deliveries.available_at").le(now()))
        .filter(NotificationDelivery::id.ne(row.id))
        .limit(SUMMARY_MOST)
        .get()
        .await?;
    let mut taken = Vec::new();
    for other in others.into_iter() {
        let Some(other) = claim(other.id).await? else {
            continue;
        };
        match judge(&other).await? {
            Verdict::Drop => cancel(other).await?,
            Verdict::Wait { until, .. } => wait(other, until, "deferred").await?,
            Verdict::Send(_) => taken.push(other),
        }
    }

    Ok(taken)
}

/// Seconds until the channel takes another, if the minute's share is used up.
async fn over_quota(channel: &str) -> laravel::Result<Option<u64>> {
    let config = config();
    let per_minute = match channel {
        MAIL => config.mail_per_minute,
        _ => config.push_per_minute,
    };
    let limit = Limit::per(per_minute, 1.minute());

    Ok(rate_limit::attempt(&format!("notify-quota:{channel}"), limit)
        .await?
        .err()
        .map(|refused| refused.retry_after().as_secs().max(1)))
}

/// How one sending ended.
#[derive(Debug)]
enum Outcome {
    Done(String),
    Temporary(String),
    /// Refused for good.
    Refused(String),
    /// It may or may not have arrived: never sent again.
    Unknown,
    /// The browser's subscription is over.
    Gone,
}

/// The host this application's message ids are made under.
fn mail_host() -> String {
    let address = laravel::url::to("/");
    let rest = address.split_once("://").map_or(address.as_str(), |(_, rest)| rest);
    let host = rest.split(['/', ':']).next().unwrap_or_default();

    if host.is_empty() {
        "localhost".to_owned()
    } else {
        host.to_owned()
    }
}

async fn send_mail(row: &NotificationDelivery, ready: &Ready, count: usize) -> Outcome {
    let id = format!("<{}@{}>", row.receipt, mail_host());
    let email = if count > 1 {
        NotificationEmail::summary(count, id.clone())
    } else {
        NotificationEmail::about(&ready.notification, id.clone())
    };
    let Err(error) = mail::to(&ready.user).send(email).await else {
        return Outcome::Done(id);
    };
    match error.downcast_ref::<SendError>() {
        Some(SendError::Permanent(code)) => Outcome::Refused(format!("smtp {code}")),
        Some(SendError::Temporary(code)) => Outcome::Temporary(format!("smtp {code}")),
        Some(SendError::Unknown) => Outcome::Unknown,
        // It failed before anything was handed to a server.
        None => Outcome::Temporary("mail".to_owned()),
    }
}

async fn send_push(row: &NotificationDelivery, ready: &Ready, count: usize) -> laravel::Result<Outcome> {
    let Some(subscription) = &ready.subscription else {
        return Ok(Outcome::Gone);
    };
    // Saved addresses are checked again: the list of services may have changed.
    if !push::allowed_endpoint(&subscription.endpoint) {
        return Ok(Outcome::Refused("push address".to_owned()));
    }
    let payload = if count > 1 {
        push::summary(count, &row.receipt, &subscription.vibration)
    } else {
        push::about(&ready.notification, &row.receipt, &subscription.vibration).await?
    };

    Ok(match transport::send(subscription, &payload).await? {
        Response::Accepted(id) => {
            let mut subscription = subscription.clone();
            update!(subscription {
                last_success_at: Some(now())
            })
            .await?;
            Outcome::Done(id)
        }
        Response::Temporary(status) => Outcome::Temporary(format!("push {status}")),
        Response::Refused(status) => Outcome::Refused(format!("push {status}")),
        Response::Gone => {
            let mut subscription = subscription.clone();
            update!(subscription {
                expired_at: Some(now())
            })
            .await?;
            Outcome::Gone
        }
    })
}

async fn attempt(id: u64) -> laravel::Result<()> {
    let Some(before) = NotificationDelivery::find(id).await?.filter(is_due) else {
        return Ok(());
    };
    let Some(mut row) = claim(id).await? else {
        return Ok(());
    };
    let ready = match judge(&row).await? {
        Verdict::Drop => return cancel(row).await,
        Verdict::Wait { until, held } => {
            return wait(row, until, if held { "deferred" } else { "pending" }).await;
        }
        Verdict::Send(ready) => ready,
    };
    if let Some(seconds) = over_quota(&row.channel).await? {
        let seconds = i64::try_from(seconds).unwrap_or(60);
        return wait(row, now() + seconds.seconds(), "pending").await;
    }
    let held = if before.state == "deferred" && row.attempts == 0 && row.priority < 2 {
        held_with(&row).await?
    } else {
        Vec::new()
    };
    let count = held.len() + 1;
    let attempts = row.attempts + 1;
    update!(row { attempts: attempts }).await?;
    let outcome = match row.channel.as_str() {
        MAIL => send_mail(&row, &ready, count).await,
        _ => send_push(&row, &ready, count).await?,
    };

    let fallback = matches!(outcome, Outcome::Refused(_) | Outcome::Gone)
        || matches!(outcome, Outcome::Temporary(_) if retry_after(attempts).is_none());
    let merged = matches!(outcome, Outcome::Done(_) | Outcome::Unknown);
    finish(row, outcome, attempts).await?;
    for mut other in held {
        if merged {
            update!(other {
                state: "merged",
                sent_at: Some(now()),
                queued_at: None::<Timestamp>,
            })
            .await?;
        } else {
            wait(other, now() + 1.minute(), "deferred").await?;
        }
    }
    if fallback {
        other_channel(&ready, id).await?;
    }

    Ok(())
}

/// How long to wait after the `attempts`th try, or `None` when that was the last.
pub fn retry_after(attempts: i64) -> Option<i64> {
    usize::try_from(attempts - 1)
        .ok()
        .and_then(|tried| RETRY_MINUTES.get(tried).copied())
}

async fn finish(mut row: NotificationDelivery, outcome: Outcome, attempts: i64) -> laravel::Result<()> {
    let code = |text: String| Some(text.chars().take(ERROR_LENGTH).collect::<String>());
    let (state, kind, error) = match outcome {
        Outcome::Done(id) => {
            return update!(row {
                state: "sent",
                sent_at: Some(now()),
                provider_id: Some(id),
                error_kind: None::<String>,
                last_error: None::<String>,
                queued_at: row.queued_at.or_else(|| Some(now())),
            })
            .await;
        }
        Outcome::Temporary(text) => match retry_after(attempts) {
            Some(minutes) => {
                return update!(row {
                    state: "failed",
                    available_at: now() + minutes.minutes(),
                    queued_at: None::<Timestamp>,
                    error_kind: Some("temporary".to_owned()),
                    last_error: code(text),
                })
                .await;
            }
            None => ("dead", "temporary", code(text)),
        },
        Outcome::Refused(text) => ("dead", "permanent", code(text)),
        Outcome::Unknown => ("dead", "unknown", None),
        Outcome::Gone => ("dead", "gone", None),
    };

    update!(row {
        state: state,
        error_kind: Some(kind.to_owned()),
        last_error: error,
    })
    .await
}

/// What could not be sent one way goes the other, where the reader wants that too. A row per
/// channel is written once, so this never sends a second time.
async fn other_channel(ready: &Ready, failed: u64) -> laravel::Result<()> {
    let Some(row) = NotificationDelivery::find(failed).await? else {
        return Ok(());
    };
    let notification = &ready.notification;
    let Some(kind) = Kind::parse(&notification.kind) else {
        return Ok(());
    };
    let config = config();
    let settings = settings::of(notification.user_id).await?;
    let channels = preferences::still_wanted(notification.user_id, &settings, notification, None).await?;
    if row.channel == PUSH && config.mail && channels.email && kind.mailed() {
        queue(notification, MAIL, MAIL, now()).await?;
    }
    if row.channel == MAIL && config.push_active() && kind.pushed() {
        for subscription in push::targets(notification.user_id, channels, settings.active_only).await? {
            queue(notification, PUSH, &subscription.id.to_string(), now()).await?;
        }
    }

    Ok(())
}

/// Ends what has not left yet for a browser that is detached.
pub async fn cancel_target(user: u64, target: &str) -> laravel::Result<()> {
    update!(
        NotificationDelivery::query()
            .filter(NotificationDelivery::user_id.eq(user))
            .filter(NotificationDelivery::channel.eq(PUSH) & NotificationDelivery::target.eq(target))
            .filter(col("notification_deliveries.state").is_in(WAITING)) {
            state: "cancelled",
            cancelled_at: Some(now()),
        }
    )
    .await?;

    Ok(())
}

/// A postponed event is pushed again when its time comes, and one brought back is not.
pub async fn remind(notification: u64, until: Option<Timestamp>) -> laravel::Result<()> {
    let pushes = || {
        NotificationDelivery::query()
            .filter(NotificationDelivery::notification_id.eq(notification))
            .filter(NotificationDelivery::channel.eq(PUSH))
    };
    match until {
        Some(until) => {
            update!(
                pushes().filter(
                    col("notification_deliveries.state").is_in(["pending", "failed", "deferred", "sent", "delivered"])
                ) {
                    state: "pending",
                    available_at: until,
                    attempts: 0_i64,
                    queued_at: None::<Timestamp>,
                    confirmed_at: None::<Timestamp>,
                }
            )
            .await?;
        }
        None => {
            update!(
                pushes()
                    .filter(NotificationDelivery::state.eq("pending"))
                    .filter(col("notification_deliveries.sent_at").is_not_null()) {
                    state: "sent",
                }
            )
            .await?;
        }
    }

    Ok(())
}

/// A browser has the push: kept once, at the first word of it. `false` for a receipt that is
/// not this account's.
pub async fn confirm(user: u64, receipt: &str) -> laravel::Result<bool> {
    let mine = || {
        NotificationDelivery::query()
            .filter(NotificationDelivery::user_id.eq(user))
            .filter(NotificationDelivery::receipt.eq(receipt) & NotificationDelivery::channel.eq(PUSH))
    };
    if !mine().exists().await? {
        return Ok(false);
    }
    update!(
        mine()
            .filter(col("notification_deliveries.confirmed_at").is_null())
            .filter(col("notification_deliveries.sent_at").is_not_null()) {
            state: "delivered",
            confirmed_at: Some(now()),
        }
    )
    .await?;

    Ok(true)
}

const HISTORY_PAGE: u64 = 20;
/// What a sending can have ended on, as the filter offers it.
pub const ERRORS: [&str; 4] = ["temporary", "permanent", "unknown", "gone"];

/// What to show of the history. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct HistoryFilters {
    pub channel: String,
    pub state: String,
    pub error: String,
}

/// One sending as its reader sees it: the stages it passed and nothing of what it said.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sending {
    pub id: u64,
    pub event: u64,
    /// The topic of the event, where it is still in the reader's list.
    pub topic: Option<String>,
    pub channel: String,
    pub state: String,
    pub error_kind: Option<String>,
    pub attempts: i64,
    pub created_at: Timestamp,
    pub queued_at: Option<Timestamp>,
    pub sent_at: Option<Timestamp>,
    pub confirmed_at: Option<Timestamp>,
    /// When it is next tried, while it waits.
    pub waits_until: Option<Timestamp>,
    /// Seconds from one stage to the next.
    pub queued_after: Option<i64>,
    pub sent_after: Option<i64>,
    pub confirmed_after: Option<i64>,
}

fn history_of(user: u64, filters: &HistoryFilters) -> Condition {
    let nothing = || col("notification_deliveries.id").is_null();
    let mut wanted = col("notification_deliveries.user_id").eq(user);
    let choices: [(&str, &str, &[&str]); 3] = [
        ("notification_deliveries.channel", &filters.channel, &[MAIL, PUSH]),
        ("notification_deliveries.state", &filters.state, &STATES),
        ("notification_deliveries.error_kind", &filters.error, &ERRORS),
    ];
    for (column, value, known) in choices {
        if value.is_empty() {
            continue;
        }
        wanted = if known.contains(&value) {
            wanted & col(column).eq(value)
        } else {
            wanted & nothing()
        };
    }

    wanted
}

pub async fn history_count(user: u64, filters: &HistoryFilters) -> laravel::Result<u64> {
    NotificationDelivery::query()
        .filter(history_of(user, filters))
        .count()
        .await
}

fn between(from: Option<Timestamp>, to: Option<Timestamp>) -> Option<i64> {
    from.zip(to)
        .map(|(from, to)| (to.as_second() - from.as_second()).max(0))
}

/// The reader's own sendings, newest first.
pub async fn history(
    user: u64,
    filters: &HistoryFilters,
    cursor: Option<String>,
) -> laravel::Result<Scrolled<Sending>> {
    let rows = NotificationDelivery::query()
        .filter(history_of(user, filters))
        .order_by(NotificationDelivery::id.desc())
        .cursor_paginate(HISTORY_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let rows: Vec<NotificationDelivery> = rows.into_items().into_iter().collect();
    let events: Vec<u64> = rows.iter().map(|row| row.notification_id).collect();
    let topics: HashMap<u64, String> = Notification::query()
        .filter(Notification::user_id.eq(user) & Notification::id.is_in(events))
        .filter(col("notifications.deleted_at").is_null())
        .get()
        .await?
        .into_iter()
        .map(|event| (event.id, event.topic))
        .collect();
    let data = rows
        .into_iter()
        .map(|row| Sending {
            id: row.id,
            event: row.notification_id,
            topic: topics.get(&row.notification_id).cloned(),
            queued_after: between(Some(row.created_at), row.queued_at),
            sent_after: between(row.queued_at.or(Some(row.created_at)), row.sent_at),
            confirmed_after: between(row.sent_at, row.confirmed_at),
            waits_until: Some(row.available_at).filter(|at| WAITING.contains(&row.state.as_str()) && *at > now()),
            channel: row.channel,
            state: row.state,
            error_kind: row.error_kind,
            attempts: row.attempts,
            created_at: row.created_at,
            queued_at: row.queued_at,
            sent_at: row.sent_at,
            confirmed_at: row.confirmed_at,
        })
        .collect();

    Ok(Scrolled {
        data,
        current: cursor,
        next,
    })
}

/// Deletes finished rows older than they are kept.
pub async fn prune() -> laravel::Result<u64> {
    let before = now() - (config().delivery_days * 24).hours();

    NotificationDelivery::query()
        .filter(col("notification_deliveries.state").is_in(FINISHED))
        .filter(col("notification_deliveries.updated_at").lt(before))
        .delete()
        .await
}
