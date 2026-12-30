//! Friend requests. One row per pair, written over by whoever asks next. A refusal is never
//! told: the sender only ever learns that a request cannot be sent right now.

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::{Field, RuleError, ValidationRule};
use serde::{Deserialize, Serialize};

use super::{Page, PersonSummary, befriend, ids_condition, mutual_count, pair, summaries, told_mutual_count};
use crate::config::friends::FriendsConfig;
use crate::domain::notifications::{self, About, Event, Kind, access};
use crate::domain::privacy::policy;
use crate::domain::profiles::{self, PublicCard};
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, blocking, circles, day_start, follows, friends};
use crate::events::MassFriendRequests;
use crate::models::{FriendRequest, FriendshipSource, Profile, RequestStatus, User, WhoCanRequest};

const PER_PAGE: u64 = 20;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// An introduction carries words, not addresses.
pub struct NoLinks;

impl ValidationRule for NoLinks {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if field.value.and_then(|value| value.as_str()).is_some_and(has_link) {
            return Err(field.reject(laravel::lang::get!("validation_rule.no_links")));
        }

        Ok(())
    }
}

/// A scheme, `www.` or something shaped like a domain: letters or digits, a dot and at least
/// two letters.
pub fn has_link(text: &str) -> bool {
    let text = text.to_lowercase();
    if text.contains("://") || text.contains("www.") {
        return true;
    }

    text.split(|c: char| c.is_whitespace()).any(|word| {
        let chars: Vec<char> = word.chars().collect();
        chars.iter().enumerate().any(|(at, c)| {
            *c == '.'
                && at > 0
                && chars[at - 1].is_alphanumeric()
                && chars[at + 1..].iter().take_while(|c| c.is_alphabetic()).count() >= 2
        })
    })
}

/// Today's calendar date in UTC, against which postponed requests come back.
pub fn today() -> Date {
    now().in_tz("UTC").expect("UTC always exists").date()
}

/// Still waiting for an answer; the clock decides, not the nightly tidying.
fn open() -> Condition {
    col("friend_requests.status").eq("pending") & col("friend_requests.expires_at").gt(now())
}

fn is_open(row: &FriendRequest) -> bool {
    row.status == RequestStatus::Pending && row.expires_at > now()
}

async fn of_pair(one: u64, other: u64) -> laravel::Result<Option<FriendRequest>> {
    let (min, max) = pair(one, other);

    FriendRequest::query()
        .filter(FriendRequest::min_user_id.eq(min) & FriendRequest::max_user_id.eq(max))
        .first()
        .await
}

/// How sending a request ended. Only `Sent` changed anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Sent,
    /// Their request is waiting for an answer: accept that one instead.
    TheyAsked,
    /// Asked before and still waiting.
    AlreadyAsked,
    AlreadyFriends,
    Yourself,
    /// Nobody whose profile the sender can see.
    NotFound,
    /// Cooling down, refused for good, paused, closed or blocked: one answer for all.
    Unavailable,
    /// Too many of the sender's requests wait already.
    TooManyPending,
    TooFast,
}

/// Whether `recipient` takes requests from `sender`, without telling why not.
async fn accepts_from(recipient: u64, sender: u64) -> laravel::Result<bool> {
    if friends::pref(recipient, sender)
        .await?
        .is_some_and(|pref| pref.refuses_requests)
    {
        return Ok(false);
    }
    let settings = friends::settings::of(recipient).await?;
    if settings.requests_paused {
        return Ok(false);
    }

    Ok(match settings.who_can_request {
        WhoCanRequest::Members => true,
        WhoCanRequest::FriendsOfFriends => mutual_count(sender, recipient).await? > 0,
        WhoCanRequest::Nobody => false,
    })
}

/// Why a new request cannot be written now, if something stands in the way.
async fn obstacle(sender: u64, recipient: u64) -> laravel::Result<Option<Sent>> {
    if friends::are_friends(sender, recipient).await? {
        return Ok(Some(Sent::AlreadyFriends));
    }
    let row = of_pair(sender, recipient).await?;
    if let Some(row) = &row {
        if is_open(row) {
            return Ok(Some(if row.requester_id == sender {
                Sent::AlreadyAsked
            } else {
                Sent::TheyAsked
            }));
        }
        // The pause after a decline holds only for the one who was declined.
        if row.requester_id == sender && row.cooldown_until.is_some_and(|until| until > now()) {
            return Ok(Some(Sent::Unavailable));
        }
    }
    if !blocking::request_allowed(sender, recipient).await? || !accepts_from(recipient, sender).await? {
        return Ok(Some(Sent::Unavailable));
    }

    Ok(None)
}

pub async fn send(sender: &User, recipient: u64, intro: Option<String>) -> laravel::Result<Sent> {
    shared::then_changed(Source::Graph, async {
        if sender.id == recipient {
            return Ok(Sent::Yourself);
        }
        let (Some(user), Some(profile)) = (User::find(recipient).await?, profiles::find(recipient).await?) else {
            return Ok(Sent::NotFound);
        };
        if profiles::card_for(&user, &profile, Some(sender.id)).await?.is_none() {
            return Ok(Sent::NotFound);
        }
        if !accounts::is_visible(sender) {
            return Ok(Sent::Unavailable);
        }
        let found = obstacle(sender.id, recipient).await?;
        if matches!(found, Some(Sent::AlreadyFriends | Sent::AlreadyAsked | Sent::TheyAsked)) {
            return Ok(found.expect("matched above"));
        }
        // Every further attempt counts, refused ones too: rows are reused and would not.
        let limit = Limit::per(
            laravel::config().section::<FriendsConfig>().burst_per_hour,
            60.minutes(),
        );
        if rate_limit::attempt(&format!("friend-requests:{}", sender.id), limit)
            .await?
            .is_err()
        {
            tracing::warn!(user = sender.id, "friend requests sent unusually fast");
            MassFriendRequests { user: sender.id }.dispatch().await?;

            return Ok(Sent::TooFast);
        }
        if let Some(found) = found {
            return Ok(found);
        }
        let waiting = FriendRequest::query()
            .filter(FriendRequest::requester_id.eq(sender.id))
            .filter(open())
            .count()
            .await?;
        if waiting >= laravel::config().section::<FriendsConfig>().pending_limit {
            return Ok(Sent::TooManyPending);
        }
        let sender = sender.id;
        let intro = intro.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
        let written = db::transaction(async |_| write(sender, recipient, intro).await).await;

        match written {
            // Both asked in the same moment; whoever came second finds the other's request.
            Err(error) if db::is_unique_violation(&error) => {
                Ok(obstacle(sender, recipient).await?.unwrap_or(Sent::Unavailable))
            }
            other => other,
        }
    })
    .await
}

async fn write(sender: u64, recipient: u64, intro: Option<String>) -> laravel::Result<Sent> {
    // Asked again inside the transaction: a block or a crossing request may have just landed.
    if let Some(found) = obstacle(sender, recipient).await? {
        return Ok(found);
    }
    let sent = now();
    let expires = sent + (i64::from(laravel::config().section::<FriendsConfig>().request_expiry_days) * 24).hours();
    let existing = of_pair(sender, recipient).await?;
    let words = intro.clone();
    match existing {
        Some(mut row) => {
            update!(row {
                requester_id: sender,
                recipient_id: recipient,
                status: RequestStatus::Pending,
                intro: intro,
                sent_at: sent,
                expires_at: expires,
                decided_at: None::<Timestamp>,
                snoozed_until: None::<Date>,
                cooldown_until: None::<Timestamp>,
            })
            .await?;
        }
        None => {
            let (min, max) = pair(sender, recipient);
            create!(FriendRequest {
                min_user_id: min,
                max_user_id: max,
                requester_id: sender,
                recipient_id: recipient,
                status: RequestStatus::Pending,
                intro: intro,
                sent_at: sent,
                expires_at: expires,
            })
            .await?;
        }
    }
    if let Some(row) = of_pair(sender, recipient).await? {
        let key = access::friend_request_key(&row);
        let mut event = Event::new(recipient, Kind::FriendRequest, key, About::FriendRequest(row.id))
            .by(sender)
            .until(row.expires_at);
        event.text = words.as_deref();
        notifications::record(event).await?;
    }

    Ok(Sent::Sent)
}

/// How answering or withdrawing a request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Done,
    /// Not a request of this person in this role.
    NotFound,
    /// Withdrawn, expired or no longer possible.
    Gone,
}

async fn incoming_row(recipient: u64, id: u64) -> laravel::Result<Option<FriendRequest>> {
    FriendRequest::query()
        .filter(FriendRequest::id.eq(id) & FriendRequest::recipient_id.eq(recipient))
        .first()
        .await
}

/// Accepts, after asking again whether the two may still be friends.
pub async fn accept(user: &User, id: u64) -> laravel::Result<Answer> {
    shared::then_changed(Source::Graph, async {
        let outcome = db::transaction(async |_| {
            let Some(row) = incoming_row(user.id, id).await? else {
                return Ok(Answer::NotFound);
            };
            // Sent twice.
            if row.status == RequestStatus::Accepted && friends::are_friends(user.id, row.requester_id).await? {
                return Ok(Answer::Done);
            }
            if !is_open(&row) {
                return Ok(Answer::Gone);
            }
            let other = User::find(row.requester_id).await?;
            let allowed = accounts::is_visible(user)
                && other.as_ref().is_some_and(accounts::is_visible)
                && !blocking::between(user.id, row.requester_id).await?;
            if !allowed {
                return Ok(Answer::Gone);
            }
            let source = if mutual_count(user.id, row.requester_id).await? > 0 {
                FriendshipSource::MutualFriends
            } else {
                FriendshipSource::Profile
            };
            let changed = update!(
                FriendRequest::query()
                    .filter(FriendRequest::id.eq(id) & FriendRequest::recipient_id.eq(user.id))
                    .filter(open()) {
                    status: RequestStatus::Accepted,
                    decided_at: Some(now()),
                    snoozed_until: None::<Date>,
                }
            )
            .await?;
            if changed == 0 {
                return Ok(Answer::Gone);
            }
            befriend(row.requester_id, user.id, source).await?;
            let key = format!("friends:{}:{}", row.id, row.sent_at.as_millisecond());
            let event = Event::new(row.requester_id, Kind::FriendAccepted, key, About::Person(user.id)).by(user.id);
            notifications::record(event).await?;

            Ok(Answer::Done)
        })
        .await;

        match outcome {
            Err(error) if db::is_unique_violation(&error) => Ok(Answer::Done),
            other => other,
        }
    })
    .await
}

/// Declines without telling and without counting anything against the sender. With `forbid`
/// they cannot ask again until the owner takes that back.
pub async fn decline(user: u64, id: u64, forbid: bool) -> laravel::Result<Answer> {
    shared::then_changed(Source::Graph, async {
        db::transaction(async |_| {
            let Some(mut row) = incoming_row(user, id).await? else {
                return Ok(Answer::NotFound);
            };
            if forbid {
                let mut pref = friends::pref_row(user, row.requester_id).await?;
                update!(pref { refuses_requests: true }).await?;
            }
            if is_open(&row) {
                let pause =
                    now() + (i64::from(laravel::config().section::<FriendsConfig>().cooldown_days) * 24).hours();
                update!(row {
                    status: RequestStatus::Declined,
                    decided_at: Some(now()),
                    snoozed_until: None::<Date>,
                    cooldown_until: Some(pause),
                })
                .await?;
            }

            Ok(Answer::Done)
        })
        .await
    })
    .await
}

/// Takes back one's own request. Answered the same whatever became of it, so that asking to
/// cancel tells nothing about a decline.
pub async fn cancel(user: u64, id: u64) -> laravel::Result<Answer> {
    shared::then_changed(Source::Graph, async {
        let row = FriendRequest::query()
            .filter(FriendRequest::id.eq(id) & FriendRequest::requester_id.eq(user))
            .first()
            .await?;
        let Some(row) = row else {
            return Ok(Answer::NotFound);
        };
        update!(
            FriendRequest::query()
                .filter(FriendRequest::id.eq(row.id) & FriendRequest::requester_id.eq(user))
                .filter(col("friend_requests.status").eq("pending")) {
                status: RequestStatus::Cancelled,
                decided_at: Some(now()),
                snoozed_until: None::<Date>,
            }
        )
        .await?;
        notifications::source_removed(About::FriendRequest(row.id)).await?;

        Ok(Answer::Done)
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snooze {
    Done,
    NotFound,
    /// The day is not ahead, or the request lapses before it.
    BadDate,
}

/// Puts the decision off until a day, or with `None` brings the request back.
pub async fn snooze(user: u64, id: u64, until: Option<Date>) -> laravel::Result<Snooze> {
    shared::then_changed(Source::Graph, async {
        let Some(mut row) = incoming_row(user, id).await?.filter(is_open) else {
            return Ok(Snooze::NotFound);
        };
        if let Some(day) = until {
            let last = row.expires_at.in_tz("UTC")?.date();
            if day <= today() || day > last {
                return Ok(Snooze::BadDate);
            }
        }
        update!(row { snoozed_until: until }).await?;

        Ok(Snooze::Done)
    })
    .await
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    #[default]
    Incoming,
    Outgoing,
    Later,
}

/// What to show of one tab. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    pub from: String,
    pub to: String,
    pub mutual: String,
    /// One of the recipient's circles: senders who share a friend from it.
    pub circle: String,
    /// The reader's time zone, for the two days.
    pub zone: String,
}

/// Of the people waiting on the other side of `user`'s requests, those whose friend list
/// `user` may see. Whether somebody shares a friend is a fact from that list.
async fn open_lists(user: u64) -> laravel::Result<Vec<u64>> {
    let rows = FriendRequest::query()
        .filter(open() & (col("friend_requests.requester_id").eq(user) | col("friend_requests.recipient_id").eq(user)))
        .get()
        .await?;
    let mut shown = Vec::new();
    for row in rows.iter() {
        let other = if row.requester_id == user {
            row.recipient_id
        } else {
            row.requester_id
        };
        if policy::may_see_friend_list(other, Some(user)).await? {
            shown.push(other);
        }
    }

    Ok(shown)
}

/// Rows whose `column` holds somebody who shares a friend with `user`, of those `user` sees.
fn shares_a_friend(column: &str, user: u64) -> Condition {
    super::friends_of(column, |known| {
        ids_condition(known, user) & super::shown_to(known, user)
    })
}

async fn listed(user: u64, tab: Tab, filters: &Filters) -> laravel::Result<Condition> {
    let (mine, theirs) = match tab {
        Tab::Outgoing => ("friend_requests.requester_id", "friend_requests.recipient_id"),
        Tab::Incoming | Tab::Later => ("friend_requests.recipient_id", "friend_requests.requester_id"),
    };
    let visible = col(theirs).is_in(db::table("users").select(["id"]).filter(accounts::visible()));
    let (blocked, blockers) = blocking::hidden_from(user);
    let mut wanted = col(mine).eq(user) & open() & visible & !col(theirs).is_in(blocked) & !col(theirs).is_in(blockers);
    let snoozed = col("friend_requests.snoozed_until");
    wanted = match tab {
        Tab::Outgoing => wanted,
        // Somebody the owner quieted is not heard from, and is never told.
        Tab::Incoming => {
            wanted & !col(theirs).is_in(blocking::quieted_ids(user)) & (snoozed.clone().is_null() | snoozed.le(today()))
        }
        Tab::Later => wanted & !col(theirs).is_in(blocking::quieted_ids(user)) & snoozed.gt(today()),
    };
    let nothing = || db::any(std::iter::empty::<Condition>());
    if !filters.from.is_empty() {
        wanted = match day_start(&filters.from, 0, &filters.zone) {
            Some(start) => wanted & col("friend_requests.sent_at").ge(start),
            None => wanted & nothing(),
        };
    }
    if !filters.to.is_empty() {
        wanted = match day_start(&filters.to, 1, &filters.zone) {
            Some(end) => wanted & col("friend_requests.sent_at").lt(end),
            None => wanted & nothing(),
        };
    }

    // Both filters below would otherwise tell what a hidden friend list holds.
    if !filters.circle.is_empty() || !filters.mutual.is_empty() {
        let shown = open_lists(user).await?;
        wanted = if shown.is_empty() {
            wanted & nothing()
        } else {
            wanted & col(theirs).is_in(shown)
        };
    }

    if !filters.circle.is_empty() {
        wanted = match filters.circle.parse() {
            Ok(circle) => {
                wanted
                    & super::friends_of(theirs, |known| {
                        ids_condition(known, user)
                            & circles::in_circle(known, user, circle)
                            & super::shown_to(known, user)
                    })
            }
            Err(_) => wanted & nothing(),
        };
    }

    Ok(match filters.mutual.as_str() {
        "" => wanted,
        "yes" => wanted & shares_a_friend(theirs, user),
        _ => wanted & nothing(),
    })
}

/// How many requests of a tab match.
pub async fn count(user: u64, tab: Tab, filters: &Filters) -> laravel::Result<u64> {
    FriendRequest::query()
        .filter(listed(user, tab, filters).await?)
        .count()
        .await
}

/// [`count`] for the screens, kept until a relation or the owner's own choices change.
pub async fn cached_count(user: u64, tab: Tab, filters: &Filters) -> laravel::Result<u64> {
    let what = format!("request-count:{tab:?}:{filters:?}");
    let sources = [Source::Own(user), Source::Graph];

    shared::remember(user, &what, &sources, shared::NUMBERS_MINUTES, || {
        count(user, tab, filters)
    })
    .await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestRow {
    pub id: u64,
    pub person: PersonSummary,
    pub intro: Option<String>,
    pub sent_at: Timestamp,
    pub expires_at: Timestamp,
    pub snoozed_until: Option<Date>,
    pub mutual: u64,
    /// What the recipient may see of the sender before answering; nothing if it is hidden.
    pub preview: Option<PublicCard>,
}

/// One tab of the owner's requests, newest first.
pub async fn list(user: u64, tab: Tab, filters: &Filters) -> laravel::Result<Page<RequestRow>> {
    let rows: Paginator<FriendRequest> = FriendRequest::query()
        .filter(listed(user, tab, filters).await?)
        .order_by(FriendRequest::sent_at.desc())
        .order_by(FriendRequest::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let rows = rows.into_items();
    let other = |row: &FriendRequest| match tab {
        Tab::Outgoing => row.recipient_id,
        Tab::Incoming | Tab::Later => row.requester_id,
    };
    let ids: Vec<u64> = rows.iter().map(other).collect();
    let people = summaries(user, &ids).await?;
    let mut items = Vec::new();
    for row in rows {
        let id = other(&row);
        let Some(person) = people.iter().find(|person| person.id == id).cloned() else {
            continue;
        };
        let preview = match tab {
            Tab::Outgoing => None,
            Tab::Incoming | Tab::Later => preview(user, id).await?,
        };
        items.push(RequestRow {
            id: row.id,
            person,
            intro: row.intro,
            sent_at: row.sent_at,
            expires_at: row.expires_at,
            snoozed_until: row.snoozed_until,
            mutual: told_mutual_count(user, id).await?,
            preview,
        });
    }

    Ok(Page {
        items,
        total,
        previous,
        next,
    })
}

async fn preview(viewer: u64, id: u64) -> laravel::Result<Option<PublicCard>> {
    let (Some(user), Some(profile)) = (
        User::find(id).await?,
        Profile::first_where(Profile::user_id.eq(id)).await?,
    ) else {
        return Ok(None);
    };

    profiles::card_for(&user, &profile, Some(viewer)).await
}

/// How one member stands to the owner of a profile, for the buttons on it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relationship {
    pub state: State,
    pub request_id: Option<u64>,
    /// Who the owner takes requests from, in general. Nothing personal shows here.
    pub conditions: WhoCanRequest,
    pub mutual: u64,
    /// Following is apart from friendship and offered beside it.
    pub follow: follows::State,
    /// Following would begin at once, so the button can show it before the answer.
    pub follow_at_once: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    None,
    Incoming,
    Outgoing,
    Friends,
    /// The owner's general settings leave no way to ask.
    Unavailable,
}

pub async fn relationship(viewer: u64, owner: u64) -> laravel::Result<Relationship> {
    let settings = friends::settings::of(owner).await?;
    let mutual = mutual_count(viewer, owner).await?;
    let conditions = if settings.requests_paused {
        WhoCanRequest::Nobody
    } else {
        settings.who_can_request
    };
    let open_row = of_pair(viewer, owner).await?.filter(is_open);
    let (state, request_id) = if friends::are_friends(viewer, owner).await? {
        (State::Friends, None)
    } else if let Some(row) = open_row {
        let state = if row.requester_id == viewer {
            State::Outgoing
        } else {
            State::Incoming
        };
        (state, Some(row.id))
    } else {
        // A personal refusal or a pause after a decline is not shown: the button stays.
        let closed = match conditions {
            WhoCanRequest::Members => false,
            WhoCanRequest::FriendsOfFriends => mutual == 0,
            WhoCanRequest::Nobody => true,
        };
        (if closed { State::Unavailable } else { State::None }, None)
    };

    Ok(Relationship {
        state,
        request_id,
        conditions,
        // What decides the button above is not what may be said aloud.
        mutual: told_mutual_count(viewer, owner).await?,
        follow: follows::state(viewer, owner).await?,
        follow_at_once: follows::at_once(viewer, owner).await?,
    })
}

/// Marks what has lapsed. Lists and answers already ignore it, so this is only tidying.
pub async fn expire() -> laravel::Result<u64> {
    shared::then_changed(Source::Graph, async {
        let due = now();
        let lapsed = FriendRequest::query()
            .filter(col("friend_requests.status").eq("pending"))
            .filter(col("friend_requests.expires_at").le(due))
            .get()
            .await?;
        let ended = update!(
            FriendRequest::query()
                .filter(col("friend_requests.status").eq("pending"))
                .filter(col("friend_requests.expires_at").le(due)) {
                status: RequestStatus::Expired,
                snoozed_until: None::<Date>,
            }
        )
        .await?;
        for request in lapsed.into_iter() {
            notifications::source_removed(About::FriendRequest(request.id)).await?;
        }

        Ok(ended)
    })
    .await
}
