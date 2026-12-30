//! One's own friends, one friend, and the friend list a visitor may be shown.

use laravel::db::{self, Condition, col};
use laravel::model::update;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::together as contact;
use super::{PersonSummary, ids_condition, pref, pref_row, requests, shown_to, summaries};
use crate::domain::privacy::profile::{ProfilePart, ProfileRules};
use crate::domain::privacy::{self, Relation, policy};
use crate::domain::scroll::Scrolled;
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, background, blocking, circles, day_start, follows, friends, profiles};
use crate::models::{Audience, FollowPolicy, FollowStatus, FriendshipSource, RelationshipPref, User};

const PER_PAGE: u64 = 20;
/// The most that are offered in a picker of friends.
const CHOICES: u64 = 500;

/// What to show of one's friends. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    pub from: String,
    pub to: String,
    /// `newest`, `oldest`, `recent` or `quiet` (by the last time in touch), or empty for by
    /// name. Pinned friends always come first.
    pub sort: String,
    /// One of the owner's circles.
    pub circle: String,
    /// The city a friend lives in, as far as they share it with the owner.
    pub place: String,
    /// Where a friend used to work, likewise.
    pub workplace: String,
    /// The reader's time zone, for the two days.
    pub zone: String,
}

/// Friends who are shown at all: visible accounts with no block either way.
fn reachable(owner: u64) -> Condition {
    let (blocked, blockers) = blocking::hidden_from(owner);

    ids_condition("users.id", owner)
        & accounts::visible()
        & !col("users.id").is_in(blocked)
        & !col("users.id").is_in(blockers)
}

/// The friends whose friendship started within the days given.
fn since(owner: u64, from: Option<Timestamp>, before: Option<Timestamp>) -> Condition {
    let side = |known: &str, other: &str| {
        let mut rows = db::table("friendships")
            .select([other])
            .filter(col(format!("friendships.{known}")).eq(owner));
        if let Some(from) = from {
            rows = rows.filter(col("friendships.created_at").ge(from));
        }
        if let Some(before) = before {
            rows = rows.filter(col("friendships.created_at").lt(before));
        }
        rows
    };

    col("users.id").is_in(side("min_user_id", "max_user_id"))
        | col("users.id").is_in(side("max_user_id", "min_user_id"))
}

fn matching(owner: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let mut wanted = reachable(owner);
    if !filters.circle.is_empty() {
        wanted &= match filters.circle.parse() {
            Ok(circle) => circles::in_circle("users.id", owner, circle),
            Err(_) => nothing(),
        };
    }
    if !filters.place.is_empty() {
        wanted &= background::living_in("users.id", owner, &filters.place);
    }
    if !filters.workplace.is_empty() {
        wanted &= background::once_at("users.id", owner, &filters.workplace);
    }
    let bound = |date: &str, days: i64| (!date.is_empty()).then(|| day_start(date, days, &filters.zone));
    let (from, to) = (bound(&filters.from, 0), bound(&filters.to, 1));
    if from == Some(None) || to == Some(None) {
        return wanted & nothing();
    }
    if from.is_some() || to.is_some() {
        wanted &= since(owner, from.flatten(), to.flatten());
    }

    wanted
}

pub async fn count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    User::query().filter(matching(owner, filters)).count().await
}

/// [`count`] for the screens, kept until a relation or the owner's own choices change.
pub async fn cached_count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    // A friend closing a detail must take them out of the number at once.
    if !filters.place.is_empty() || !filters.workplace.is_empty() {
        return count(owner, filters).await;
    }
    let what = format!("friend-count:{filters:?}");
    let sources = [Source::Own(owner), Source::Graph];

    shared::remember(owner, &what, &sources, shared::NUMBERS_MINUTES, || {
        count(owner, filters)
    })
    .await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRow {
    /// The friend's, for the list to tell its rows apart.
    pub id: u64,
    pub person: PersonSummary,
    pub alias: Option<String>,
    pub pinned: bool,
    pub muted: bool,
    pub since: Timestamp,
    pub source: FriendshipSource,
    /// Full years today, unless the owner hid the anniversary.
    pub anniversary: Option<i16>,
}

/// How many years ago today `since` was, if it was this day of the year.
pub fn years_today(since: Date, today: Date) -> Option<i16> {
    let years = today.year() - since.year();
    let same_day = (since.month(), since.day()) == (today.month(), today.day());

    (same_day && years > 0).then_some(years)
}

async fn friend_row(owner: u64, person: PersonSummary) -> laravel::Result<Option<FriendRow>> {
    let Some(friendship) = friends::find(owner, person.id).await? else {
        return Ok(None);
    };
    let kept = pref(owner, person.id).await?;
    let hidden = kept.as_ref().is_some_and(|row| row.hide_anniversary);
    let started = friendship.created_at.in_tz("UTC")?.date();

    Ok(Some(FriendRow {
        alias: kept.as_ref().and_then(|row| row.alias.clone()),
        pinned: kept.as_ref().is_some_and(|row| row.pinned),
        muted: kept.as_ref().is_some_and(|row| row.posts_muted),
        since: friendship.created_at,
        source: friendship.source,
        anniversary: years_today(started, requests::today()).filter(|_| !hidden),
        id: person.id,
        person,
    }))
}

/// Where the next stretch of one's friends begins: after this friend, in the order of the
/// list. The name is not written into the address; it is read from the account.
struct After {
    pinned: bool,
    since: Timestamp,
    id: u64,
}

impl After {
    fn write(&self) -> String {
        format!("{}.{}.{}", u8::from(self.pinned), self.since.as_microsecond(), self.id)
    }

    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let pinned = parts.next()? == "1";
        let since = Timestamp::from_microsecond(parts.next()?.parse().ok()?).ok()?;

        Some(Self {
            pinned,
            since,
            id: parts.next()?.parse().ok()?,
        })
    }
}

/// Where the stretch after this friend begins.
async fn after(owner: u64, friend: u64) -> laravel::Result<Option<String>> {
    let Some(friendship) = friends::find(owner, friend).await? else {
        return Ok(None);
    };
    let pinned = pref(owner, friend).await?.is_some_and(|row| row.pinned);

    Ok(Some(
        After {
            pinned,
            since: friendship.created_at,
            id: friend,
        }
        .write(),
    ))
}

/// The friends that follow `after` in the list of `owner`, sorted by `sort`.
async fn following_on(owner: u64, sort: &str, after: After) -> laravel::Result<Option<Condition>> {
    // An account that is gone meanwhile leaves no name to go on from: the list starts over.
    let Some(user) = User::find(after.id).await? else {
        return Ok(None);
    };
    let by_name =
        col("users.name").gt(user.name.clone()) | (col("users.name").eq(user.name) & col("users.id").gt(after.id));
    let next = after.since.saturating_add(1.microsecond())?;
    let at_once = since(owner, Some(after.since), Some(next));
    let later = match sort {
        "newest" => since(owner, None, Some(after.since)) | (at_once & by_name),
        "oldest" => since(owner, Some(next), None) | (at_once & by_name),
        _ => by_name,
    };
    let pinned = || {
        col("users.id").is_in(
            db::table("relationship_prefs")
                .select(["other_id"])
                .filter(col("relationship_prefs.owner_id").eq(owner))
                .filter(col("relationship_prefs.pinned").eq(true)),
        )
    };

    Ok(Some(if after.pinned {
        (pinned() & later) | !pinned()
    } else {
        !pinned() & later
    }))
}

/// Friends who were not in touch for this long are offered for writing to again.
const PAUSE_DAYS: i64 = 90;
/// How many are offered at once.
const OFFERED: usize = 3;

/// What the order by last contact and the offer to get back in touch are made of.
struct Contact {
    id: u64,
    name: String,
    pinned: bool,
    muted: bool,
    snoozed: bool,
    since: Timestamp,
    last: Option<Timestamp>,
}

async fn contacts(owner: u64, wanted: Condition) -> laravel::Result<Vec<Contact>> {
    let users = User::query().filter(wanted).order_by(User::name).get().await?;
    let ids: Vec<u64> = users.iter().map(|user| user.id).collect();
    let kept = RelationshipPref::query()
        .filter(RelationshipPref::owner_id.eq(owner) & RelationshipPref::other_id.is_in(ids.clone()))
        .get()
        .await?;
    let last = contact::last_contacts(owner, &ids).await?;
    let today = requests::today();
    let mut found = Vec::new();
    for user in users {
        let Some(friendship) = friends::find(owner, user.id).await? else {
            continue;
        };
        let row = kept.iter().find(|row| row.other_id == user.id);
        found.push(Contact {
            pinned: row.is_some_and(|row| row.pinned),
            muted: row.is_some_and(|row| row.posts_muted),
            snoozed: row.and_then(|row| row.reconnect_after).is_some_and(|day| day > today),
            since: friendship.created_at,
            last: last.get(&user.id).copied(),
            id: user.id,
            name: user.name,
        });
    }

    Ok(found)
}

/// The ids in the order by last contact. A friendship counts as contact when nothing newer
/// is known, only for the longest pause first.
async fn by_contact(owner: u64, filters: &Filters) -> laravel::Result<Vec<u64>> {
    let mut found = contacts(owner, matching(owner, filters)).await?;
    let quiet = filters.sort == "quiet";
    found.sort_by(|one, other| {
        let order = if quiet {
            one.last.unwrap_or(one.since).cmp(&other.last.unwrap_or(other.since))
        } else {
            other.last.cmp(&one.last)
        };

        other
            .pinned
            .cmp(&one.pinned)
            .then(order)
            .then_with(|| one.name.cmp(&other.name))
            .then(one.id.cmp(&other.id))
    });

    Ok(found.into_iter().map(|contact| contact.id).collect())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reconnect {
    pub person: PersonSummary,
    pub alias: Option<String>,
    /// Empty where the two were never in touch in a way the owner can see.
    pub last: Option<Timestamp>,
}

/// Friends the owner has not been in touch with for a while, the longest pause first. Muted
/// friends and those put off are left out.
pub async fn reconnect(owner: u64) -> laravel::Result<Vec<Reconnect>> {
    let limit = laravel::now().timestamp() - (PAUSE_DAYS * 24).hours();
    let mut due: Vec<Contact> = contacts(owner, reachable(owner))
        .await?
        .into_iter()
        .filter(|contact| !contact.muted && !contact.snoozed && contact.last.unwrap_or(contact.since) < limit)
        .collect();
    due.sort_by_key(|contact| (contact.last.unwrap_or(contact.since), contact.id));
    due.truncate(OFFERED);
    let ids: Vec<u64> = due.iter().map(|contact| contact.id).collect();
    let mut offered = Vec::new();
    for person in summaries(owner, &ids).await? {
        let alias = pref(owner, person.id).await?.and_then(|row| row.alias);
        let last = due
            .iter()
            .find(|contact| contact.id == person.id)
            .and_then(|contact| contact.last);
        offered.push(Reconnect { person, alias, last });
    }

    Ok(offered)
}

/// Stops offering this friend for a while. `false` for anybody who is not a friend.
pub async fn put_off(owner: u64, other: u64) -> laravel::Result<bool> {
    if !friends::are_friends(owner, other).await? {
        return Ok(false);
    }
    let mut row = pref_row(owner, other).await?;
    let until = requests::today().checked_add(PAUSE_DAYS.days())?;
    update!(row {
        reconnect_after: Some(until)
    })
    .await?;

    Ok(true)
}

/// A stretch of the owner's friends, pinned first.
pub async fn list(owner: u64, filters: &Filters, cursor: Option<String>) -> laravel::Result<Scrolled<FriendRow>> {
    if ["recent", "quiet"].contains(&filters.sort.as_str()) {
        return list_by_contact(owner, filters, cursor).await;
    }
    let pinned = db::table("relationship_prefs")
        .select(["pinned"])
        .filter(col("relationship_prefs.owner_id").eq(owner))
        // Never pinned and unpinned again must sort alike: one row or none.
        .filter(col("relationship_prefs.pinned").eq(true))
        .filter(col("relationship_prefs.other_id").eq(col("users.id")))
        // Without this, a kept but unpinned friend would sort above one with nothing kept.
        .filter(col("relationship_prefs.pinned").eq(true));
    let started = db::table("friendships").select(["created_at"]).filter(
        (col("friendships.min_user_id").eq(owner) & col("friendships.max_user_id").eq(col("users.id")))
            | (col("friendships.max_user_id").eq(owner) & col("friendships.min_user_id").eq(col("users.id"))),
    );
    let mut wanted = matching(owner, filters);
    if let Some(after) = cursor.as_deref().and_then(After::read)
        && let Some(rest) = following_on(owner, &filters.sort, after).await?
    {
        wanted &= rest;
    }
    let mut query = User::query().filter(wanted).order_by(pinned.desc());
    query = match filters.sort.as_str() {
        "newest" => query.order_by(started.desc()),
        "oldest" => query.order_by(started.asc()),
        _ => query,
    };
    let found = query
        .order_by(User::name)
        .order_by(User::id)
        // One more than a stretch holds tells whether there is another.
        .limit(PER_PAGE + 1)
        .get()
        .await?;
    let mut ids: Vec<u64> = found.iter().map(|user| user.id).collect();
    let more = ids.len() as u64 > PER_PAGE;
    ids.truncate(PER_PAGE as usize);
    let mut data = Vec::new();
    for person in summaries(owner, &ids).await? {
        data.extend(friend_row(owner, person).await?);
    }
    // From the last friend asked for, not the last shown: a row may have gone meanwhile.
    let next = match ids.last() {
        Some(&last) if more => after(owner, last).await?,
        _ => None,
    };

    Ok(Scrolled {
        data,
        current: cursor,
        next,
    })
}

/// The same by last contact. The place to go on from is the last friend shown; one who is
/// gone meanwhile starts the list over.
async fn list_by_contact(
    owner: u64,
    filters: &Filters,
    cursor: Option<String>,
) -> laravel::Result<Scrolled<FriendRow>> {
    let ids = by_contact(owner, filters).await?;
    let from = cursor
        .as_deref()
        .and_then(|cursor| cursor.parse::<u64>().ok())
        .and_then(|last| ids.iter().position(|id| *id == last))
        .map_or(0, |at| at + 1);
    let page: Vec<u64> = ids.iter().skip(from).take(PER_PAGE as usize).copied().collect();
    let next = page
        .last()
        .filter(|_| from + page.len() < ids.len())
        .map(ToString::to_string);
    let mut data = Vec::new();
    for person in summaries(owner, &page).await? {
        data.extend(friend_row(owner, person).await?);
    }

    Ok(Scrolled {
        data,
        current: cursor,
        next,
    })
}

/// Every friend by name, for pickers.
pub async fn choices(owner: u64) -> laravel::Result<Vec<PersonSummary>> {
    let users = User::query()
        .filter(reachable(owner))
        .order_by(User::name)
        .limit(CHOICES)
        .get()
        .await?;
    let ids: Vec<u64> = users.iter().map(|user| user.id).collect();

    summaries(owner, &ids).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub person: PersonSummary,
    pub alias: Option<String>,
    pub date: Date,
}

/// The friends the owner wanted to write to by today.
pub async fn reminders(owner: u64) -> laravel::Result<Vec<Reminder>> {
    let due = RelationshipPref::query()
        .filter(RelationshipPref::owner_id.eq(owner))
        .filter(col("relationship_prefs.remind_on").le(requests::today()))
        .filter(col("relationship_prefs.other_id").is_in(db::table("users").select(["id"]).filter(reachable(owner))))
        .order_by(RelationshipPref::remind_on)
        .get()
        .await?;
    let ids: Vec<u64> = due.iter().map(|row| row.other_id).collect();
    let people = summaries(owner, &ids).await?;

    Ok(due
        .iter()
        .filter_map(|row| {
            let person = people.iter().find(|person| person.id == row.other_id)?.clone();

            Some(Reminder {
                person,
                alias: row.alias.clone(),
                date: row.remind_on?,
            })
        })
        .collect())
}

/// What the owner keeps about one friend.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub alias: Option<String>,
    pub note: Option<String>,
    pub pinned: bool,
    pub posts_muted: bool,
    pub remind_on: Option<Date>,
    pub hide_anniversary: bool,
}

/// What ending the friendship would take away, part by part of the two profiles.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Removal {
    /// Parts of the friend's profile the owner would no longer see.
    pub lose: Vec<&'static str>,
    /// Parts of the owner's profile the friend would no longer see.
    /// The owner's circles the friend leaves.
    pub circles: Vec<String>,
    /// What becomes of the owner's follow of them.
    pub follow: FollowAfter,
    pub they_lose: Vec<&'static str>,
    /// The friend's lists of people the owner would no longer see, and the other way round.
    pub lose_lists: Vec<&'static str>,
    pub they_lose_lists: Vec<&'static str>,
}

/// An ended friendship also leaves every circle.
fn after_unfriending(now: &Relation) -> Relation {
    Relation {
        friend: false,
        close: false,
        lists: Vec::new(),
        restricted: false,
        ..now.clone()
    }
}

/// The lists of people of `owner` that `viewer` sees only because of the friendship.
async fn friends_only_lists(owner: u64, viewer: u64) -> laravel::Result<Vec<&'static str>> {
    let now = privacy::relation(owner, Some(viewer)).await?;
    let after = after_unfriending(&now);
    let mut lost = Vec::new();
    for (subject, default, label) in [
        (policy::FRIEND_LIST, Audience::Friends, "friend_list"),
        (policy::FOLLOW_LIST, Audience::OnlyMe, "follow_list"),
    ] {
        let rule = policy::stored_rule(owner, subject, "view", default).await?;
        if privacy::decide(&rule, &now).allowed && !privacy::decide(&rule, &after).allowed {
            lost.push(label);
        }
    }

    Ok(lost)
}

/// The parts `viewer` sees on the card of `owner` only because they are friends.
async fn friends_only(owner: u64, viewer: u64) -> laravel::Result<Vec<&'static str>> {
    let Some(profile) = profiles::find(owner).await? else {
        return Ok(Vec::new());
    };
    let rules = ProfileRules::of(&profile).await?;
    let now = privacy::relation(owner, Some(viewer)).await?;
    let after = after_unfriending(&now);

    Ok(ProfilePart::ALL
        .into_iter()
        .filter(|part| rules.decide(*part, &now).allowed && !rules.decide(*part, &after).allowed)
        .map(ProfilePart::key)
        .collect())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    pub row: FriendRow,
    pub mutual: u64,
    pub kept: Kept,
    /// The friend lets friends pass their profile on, and members may open it.
    pub shareable: bool,
    pub removal: Removal,
    /// The last time the two were in touch, as the owner may see it.
    pub last_contact: Option<Timestamp>,
}

/// One friend of `owner`, or `None` for anybody else.
pub async fn friend(owner: u64, other: u64) -> laravel::Result<Option<Friend>> {
    if User::query()
        .filter(reachable(owner))
        .filter(User::id.eq(other))
        .first()
        .await?
        .is_none()
    {
        return Ok(None);
    }
    let Some(person) = friends::summary(owner, other).await? else {
        return Ok(None);
    };
    let Some(row) = friend_row(owner, person).await? else {
        return Ok(None);
    };
    let kept = pref(owner, other).await?.map_or_else(Kept::default, |kept| Kept {
        alias: kept.alias,
        note: kept.note,
        pinned: kept.pinned,
        posts_muted: kept.posts_muted,
        remind_on: kept.remind_on,
        hide_anniversary: kept.hide_anniversary,
    });
    let open_to_members = match (User::find(other).await?, profiles::find(other).await?) {
        (Some(user), Some(profile)) => {
            let rules = ProfileRules::of(&profile).await?;
            profiles::public_card(&user, &profile, &rules, &Relation::any_member()).is_some()
        }
        _ => false,
    };

    let last_contact = contact::last_contacts(owner, &[other]).await?.remove(&other);

    Ok(Some(Friend {
        last_contact,
        row,
        mutual: friends::told_mutual_count(owner, other).await?,
        kept,
        shareable: open_to_members && friends::settings::of(other).await?.contact_sharing,
        removal: Removal {
            circles: circles::containing(owner, other)
                .await?
                .into_iter()
                .map(|circle| circle.name)
                .collect(),
            follow: follow_after(owner, other).await?,
            lose: friends_only(other, owner).await?,
            they_lose: friends_only(owner, other).await?,
            lose_lists: friends_only_lists(other, owner).await?,
            they_lose_lists: friends_only_lists(owner, other).await?,
        },
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saved {
    Done,
    NotFriend,
    /// A new reminder has to be for today or later.
    PastReminder,
}

pub async fn keep(owner: u64, other: u64, kept: Kept) -> laravel::Result<Saved> {
    shared::then_changed(Source::Graph, async {
        if !friends::are_friends(owner, other).await? {
            return Ok(Saved::NotFriend);
        }
        let filled = |text: Option<String>| text.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty());
        db::transaction(async |_| {
            let mut row = pref_row(owner, other).await?;
            if let Some(day) = kept.remind_on
                && row.remind_on != Some(day)
                && day < requests::today()
            {
                return Ok(Saved::PastReminder);
            }
            let (alias, note) = (filled(kept.alias), filled(kept.note));
            update!(row {
                alias: alias,
                note: note,
                pinned: kept.pinned,
                posts_muted: kept.posts_muted,
                remind_on: kept.remind_on,
                hide_anniversary: kept.hide_anniversary,
            })
            .await?;

            Ok(Saved::Done)
        })
        .await
    })
    .await
}

/// Puts a reminder away. `false` if there was nothing of the owner's to put away.
pub async fn dismiss_reminder(owner: u64, other: u64) -> laravel::Result<bool> {
    let Some(mut row) = pref(owner, other).await? else {
        return Ok(false);
    };
    update!(row {
        remind_on: None::<Date>
    })
    .await?;

    Ok(true)
}

/// What happens to a follow when its friendship ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowAfter {
    /// There is none.
    None,
    /// It can stay or go, as the owner likes.
    CanKeep,
    /// It only exists because of the friendship.
    Ends,
}

async fn follow_after(owner: u64, other: u64) -> laravel::Result<FollowAfter> {
    let Some(row) = follows::find(owner, other)
        .await?
        .filter(|row| row.status != FollowStatus::Declined)
    else {
        return Ok(FollowAfter::None);
    };
    let ends = row.by_friendship && friends::settings::of(other).await?.follow_policy != FollowPolicy::Open;

    Ok(if ends { FollowAfter::Ends } else { FollowAfter::CanKeep })
}

/// Ends the friendship and stops each being suggested to the other.
pub async fn unfriend(owner: u64, other: u64, keep_follow: bool) -> laravel::Result<bool> {
    db::transaction(async |_| {
        if !friends::end(owner, other).await? {
            return Ok(false);
        }
        if !keep_follow {
            follows::unfollow(owner, &[other]).await?;
        }
        for (one, about) in [(owner, other), (other, owner)] {
            let mut row = pref_row(one, about).await?;
            update!(row { hide_suggestion: true }).await?;
        }

        Ok(true)
    })
    .await
}

/// Which friends of `owner` the `viewer` is shown: `None` when the list is not shared with
/// them. Narrowed to shared friends where the owner asked, before anything is counted.
pub async fn shown_to_visitor(owner: u64, viewer: u64) -> laravel::Result<Option<Condition>> {
    if !policy::may_see_friend_list(owner, Some(viewer)).await? {
        return Ok(None);
    }
    let (blocked, blockers) = blocking::hidden_from(viewer);
    let mut wanted = ids_condition("users.id", owner)
        & accounts::visible()
        & shown_to("users.id", viewer)
        & !col("users.id").is_in(blocked)
        & !col("users.id").is_in(blockers);
    if policy::friend_list_mutual_only(owner).await? {
        wanted &= ids_condition("users.id", viewer);
    }

    Ok(Some(wanted))
}

pub async fn visitor_count(wanted: Condition) -> laravel::Result<u64> {
    User::query().filter(wanted).count().await
}

/// A stretch of somebody's friend list, narrowed by [`shown_to_visitor`].
pub async fn visitor_page(
    viewer: u64,
    wanted: Condition,
    cursor: Option<String>,
) -> laravel::Result<Scrolled<PersonSummary>> {
    let rows = User::query()
        .filter(wanted)
        .order_by(User::name)
        .order_by(User::id)
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let ids: Vec<u64> = rows.into_items().iter().map(|user| user.id).collect();

    Ok(Scrolled {
        data: summaries(viewer, &ids).await?,
        current: cursor,
        next,
    })
}
