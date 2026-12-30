//! Following: one person reads what another publishes. It is apart from friendship: neither
//! starts nor ends the other. Who may follow is the author's choice, read again on every
//! request, and lists leave out whoever is hidden or blocked before anything is counted.

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use crate::config::friends::FriendsConfig;
use crate::domain::friends::{self, PersonSummary, requests};
use crate::domain::notifications::{self, About, Event, Kind};
use crate::domain::privacy::{self, policy, profile, scope};
use crate::domain::scroll::Scrolled;
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, blocking, day_start, onboarding};
use crate::models::{Follow, FollowPolicy, FollowStatus, User};

const PER_PAGE: u64 = 20;
/// The most that one action unfollows.
pub const MAX_BATCH: usize = 500;

/// How one may follow an author right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Terms {
    AtOnce { by_friendship: bool },
    OnApproval,
}

/// `None` when following is not possible, for whatever reason: the reasons are never told
/// apart.
async fn terms(viewer: u64, author: u64) -> laravel::Result<Option<Terms>> {
    if viewer == author || !blocking::request_allowed(viewer, author).await? {
        return Ok(None);
    }
    let Some(user) = User::find(author).await? else {
        return Ok(None);
    };
    if !profile::may_see_card(&user, Some(viewer)).await? {
        return Ok(None);
    }
    let settings = friends::settings::of(author).await?;

    Ok(match settings.follow_policy {
        FollowPolicy::Open => Some(Terms::AtOnce { by_friendship: false }),
        _ if settings.friends_may_follow && privacy::relation(author, Some(viewer)).await?.friend => {
            Some(Terms::AtOnce { by_friendship: true })
        }
        FollowPolicy::Approval => Some(Terms::OnApproval),
        FollowPolicy::Nobody => None,
    })
}

/// Whether following would begin without the author being asked.
pub async fn at_once(viewer: u64, author: u64) -> laravel::Result<bool> {
    Ok(matches!(terms(viewer, author).await?, Some(Terms::AtOnce { .. })))
}

pub async fn find(follower: u64, followed: u64) -> laravel::Result<Option<Follow>> {
    Follow::query()
        .filter(Follow::follower_id.eq(follower) & Follow::followed_id.eq(followed))
        .first()
        .await
}

/// What the button on a profile shows. A refusal is not told: the button stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    None,
    Pending,
    Active,
    Unavailable,
}

pub async fn state(viewer: u64, author: u64) -> laravel::Result<State> {
    Ok(match find(viewer, author).await?.map(|row| row.status) {
        Some(FollowStatus::Active) => State::Active,
        Some(FollowStatus::Pending) => State::Pending,
        _ if terms(viewer, author).await?.is_none() => State::Unavailable,
        _ => State::None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Followed {
    Followed,
    Requested,
    Already,
    Unavailable,
}

/// Follows an author, or asks to. Repeating it changes nothing.
pub async fn follow(viewer: u64, author: u64) -> laravel::Result<Followed> {
    follow_via(viewer, author, "manual").await
}

/// The ways a follow comes about. Those that are not the reader's own search can be taken
/// back together.
pub const VIA: [&str; 4] = ["manual", "address", "suggestion", "starter_set"];

/// `follow`, noting how it came about.
pub async fn follow_via(viewer: u64, author: u64, via: &str) -> laravel::Result<Followed> {
    let via = VIA.into_iter().find(|known| *known == via).unwrap_or("manual");
    let done = db::transaction(async |_| {
        shared::changed(Source::Graph).await?;
        let existing = find(viewer, author).await?;
        if existing.as_ref().is_some_and(|row| row.status == FollowStatus::Active) {
            return Ok(Followed::Already);
        }
        let Some(terms) = terms(viewer, author).await? else {
            return Ok(Followed::Unavailable);
        };
        let (status, by_friendship, started) = match terms {
            Terms::AtOnce { by_friendship } => (FollowStatus::Active, by_friendship, Some(laravel::now().timestamp())),
            Terms::OnApproval => (FollowStatus::Pending, false, None),
        };
        match existing {
            Some(mut row) => {
                if status == FollowStatus::Pending {
                    if row.status == FollowStatus::Pending {
                        return Ok(Followed::Requested);
                    }
                    if row
                        .cooldown_until
                        .is_some_and(|until| until > laravel::now().timestamp())
                    {
                        return Ok(Followed::Unavailable);
                    }
                }
                update!(row {
                    status: status,
                    by_friendship: by_friendship,
                    started_at: started,
                    paused: false,
                    paused_until: None::<Date>,
                    cooldown_until: None::<Timestamp>,
                    fave_rank: 0,
                    via: via,
                })
                .await?;
            }
            None => {
                create!(Follow {
                    follower_id: viewer,
                    followed_id: author,
                    status: status,
                    by_friendship: by_friendship,
                    started_at: started,
                    topics: "[]",
                    via: via,
                })
                .await?;
            }
        }
        announce(viewer, author, status).await?;

        Ok(if status == FollowStatus::Active {
            Followed::Followed
        } else {
            Followed::Requested
        })
    })
    .await;

    match done {
        // The same button pressed twice at once.
        Err(error) if db::is_unique_violation(&error) => Ok(Followed::Already),
        other => other,
    }
}

/// Tells the author of a new follower, once for each, or of a request to answer.
async fn announce(viewer: u64, author: u64, status: FollowStatus) -> laravel::Result<()> {
    let Some(row) = find(viewer, author).await? else {
        return Ok(());
    };
    let event = if status == FollowStatus::Active {
        Event::new(
            author,
            Kind::NewFollower,
            format!("follower:{viewer}"),
            About::Person(viewer),
        )
    } else {
        let key = format!("follow_request:{}:{}", row.id, row.updated_at.as_millisecond());
        Event::new(author, Kind::FollowRequest, key, About::Follow(row.id))
    };
    notifications::record(event.by(viewer)).await?;

    Ok(())
}

/// Stops following and withdraws waiting requests. A refusal stays on record, and the
/// friendship is not touched.
pub async fn unfollow(viewer: u64, authors: &[u64]) -> laravel::Result<u64> {
    let authors: Vec<u64> = authors.iter().copied().take(MAX_BATCH).collect();
    if authors.is_empty() {
        return Ok(0);
    }
    let rows = Follow::query()
        .filter(Follow::follower_id.eq(viewer) & Follow::followed_id.is_in(authors))
        .filter(Follow::status.ne(FollowStatus::Declined))
        .get()
        .await?;
    let mut gone = 0;
    for row in rows.into_iter() {
        row.delete().await?;
        gone += 1;
    }

    shared::changed(Source::Graph).await?;
    Ok(gone)
}

/// A row of the author's own followers, by its id.
async fn about_me(owner: u64, id: u64) -> laravel::Result<Option<Follow>> {
    Follow::query()
        .filter(Follow::id.eq(id) & Follow::followed_id.eq(owner))
        .filter(Follow::status.ne(FollowStatus::Declined))
        .first()
        .await
}

pub async fn approve(owner: u64, id: u64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        shared::changed(Source::Graph).await?;
        let Some(mut row) = about_me(owner, id).await? else {
            return Ok(false);
        };
        if row.status == FollowStatus::Active {
            return Ok(true);
        }
        if blocking::between(owner, row.follower_id).await? {
            return Ok(false);
        }
        update!(row {
            status: FollowStatus::Active,
            started_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(true)
    })
    .await
}

/// Refuses a request or removes a follower. A refused one waits before asking again; a
/// removed one is not banned.
pub async fn remove(owner: u64, id: u64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        shared::changed(Source::Graph).await?;
        let Some(mut row) = about_me(owner, id).await? else {
            return Ok(false);
        };
        if row.status == FollowStatus::Pending {
            let days = laravel::config().section::<FriendsConfig>().cooldown_days;
            let until = laravel::now().timestamp() + (i64::from(days) * 24).hours();
            update!(row {
                status: FollowStatus::Declined,
                cooldown_until: Some(until),
            })
            .await?;
        } else {
            row.delete().await?;
        }

        Ok(true)
    })
    .await
}

async fn active(viewer: u64, author: u64) -> laravel::Result<Option<Follow>> {
    Ok(find(viewer, author)
        .await?
        .filter(|row| row.status == FollowStatus::Active))
}

/// Pauses a follow, until a later day or until it is resumed.
pub async fn pause(viewer: u64, author: u64, until: Option<Date>) -> laravel::Result<bool> {
    let Some(mut row) = active(viewer, author).await? else {
        return Ok(false);
    };
    update!(row {
        paused: true,
        paused_until: until,
    })
    .await?;

    shared::changed(Source::Graph).await?;
    Ok(true)
}

pub async fn resume(viewer: u64, author: u64) -> laravel::Result<bool> {
    let Some(mut row) = active(viewer, author).await? else {
        return Ok(false);
    };
    update!(row {
        paused: false,
        paused_until: None::<Date>,
    })
    .await?;

    shared::changed(Source::Graph).await?;
    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preferred {
    Done,
    NotFollowing,
    UnknownTopic,
}

/// What of an author the follower wants to see. The feed reads it when there is one.
pub async fn prefer(
    viewer: u64,
    author: u64,
    mut topics: Vec<String>,
    hide_reposts: bool,
    originals_only: bool,
) -> laravel::Result<Preferred> {
    let Some(mut row) = active(viewer, author).await? else {
        return Ok(Preferred::NotFollowing);
    };
    topics.sort();
    topics.dedup();
    if !topics.is_empty() {
        // The portal's topics, never the author's own interests: those are shown to nobody.
        let readable = readable(viewer, author).await?;
        let offered = if readable {
            onboarding::offered_interests()
        } else {
            Vec::new()
        };
        if topics.iter().any(|topic| !offered.contains(topic)) {
            return Ok(Preferred::UnknownTopic);
        }
    }
    let topics = serde_json::to_string(&topics)?;
    update!(row {
        topics: topics,
        hide_reposts: hide_reposts,
        originals_only: originals_only,
    })
    .await?;

    shared::changed(Source::Graph).await?;
    Ok(Preferred::Done)
}

async fn readable(viewer: u64, author: u64) -> laravel::Result<bool> {
    match User::find(author).await? {
        Some(user) => profile::may_see_card(&user, Some(viewer)).await,
        None => Ok(false),
    }
}

/// Whether others may send `owner` invitations to follow in bulk. Whatever sends such
/// invitations asks this first.
pub async fn may_invite(owner: u64) -> laravel::Result<bool> {
    Ok(friends::settings::of(owner).await?.follow_invites)
}

fn paused_now() -> Condition {
    col("follows.paused").eq(true)
        & (col("follows.paused_until").is_null() | col("follows.paused_until").gt(requests::today()))
}

pub(crate) fn is_paused(row: &Follow) -> bool {
    row.paused && row.paused_until.is_none_or(|until| until > requests::today())
}

/// Accounts `viewer` comes across at all.
pub(crate) fn around(column: &str, viewer: u64) -> Condition {
    let (blocked, blockers) = blocking::hidden_from(viewer);

    col(column).is_in(db::table("users").select(["id"]).filter(accounts::visible()))
        & !col(column).is_in(blocked)
        & !col(column).is_in(blockers)
}

/// The authors whose publications reach `viewer`: followed, not paused and still open to them.
pub async fn followed_ids(viewer: u64) -> laravel::Result<Vec<u64>> {
    let open = db::table("profiles")
        .select(["user_id"])
        .filter(scope::readable_profiles(Some(viewer)));
    let rows = Follow::query()
        .filter(Follow::follower_id.eq(viewer) & Follow::status.eq(FollowStatus::Active))
        .filter(!paused_now())
        .filter(around("follows.followed_id", viewer))
        .filter(col("follows.followed_id").is_in(open))
        .get()
        .await?;

    Ok(rows.iter().map(|row| row.followed_id).collect())
}

/// The active follows whose author still reaches `viewer`, paused ones included.
pub(crate) async fn reaching(viewer: u64) -> laravel::Result<Vec<Follow>> {
    let open = db::table("profiles")
        .select(["user_id"])
        .filter(scope::readable_profiles(Some(viewer)));

    Ok(Follow::query()
        .filter(Follow::follower_id.eq(viewer) & Follow::status.eq(FollowStatus::Active))
        .filter(around("follows.followed_id", viewer))
        .filter(col("follows.followed_id").is_in(open))
        .order_by(Follow::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Which side of the follows to list. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    /// Empty for whom one follows, `followers`, `mutual` or `requests`.
    pub kind: String,
    /// `active`, `paused` or `pending`.
    pub status: String,
    pub from: String,
    pub to: String,
    pub zone: String,
}

impl Filters {
    /// Whether the other person is the follower.
    fn incoming(&self) -> bool {
        matches!(self.kind.as_str(), "followers" | "requests")
    }
}

/// The rows where the other side follows `owner` back.
fn returned(owner: u64) -> db::Builder {
    db::table("follows")
        .select(["follower_id"])
        .filter(col("follows.followed_id").eq(owner) & col("follows.status").eq("active"))
}

fn matching(owner: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let status = |status: &str| col("follows.status").eq(status);
    let mine = || col("follows.follower_id").eq(owner);
    let theirs = || col("follows.followed_id").eq(owner);
    let (mut wanted, other) = match filters.kind.as_str() {
        "" => (mine() & !status("declined"), "follows.followed_id"),
        "mutual" => (
            mine() & status("active") & col("follows.followed_id").is_in(returned(owner)),
            "follows.followed_id",
        ),
        "followers" => (theirs() & status("active"), "follows.follower_id"),
        "requests" => (
            theirs() & status("pending") & !col("follows.follower_id").is_in(blocking::quieted_ids(owner)),
            "follows.follower_id",
        ),
        _ => return nothing(),
    };
    wanted &= around(other, owner);
    // Whether a follower paused or how they set their follow is theirs alone: from the
    // author's side a paused follow reads like any other.
    wanted &= match filters.status.as_str() {
        "" => return dated(wanted, filters),
        "active" if filters.incoming() => status("active"),
        "active" => status("active") & !paused_now(),
        "paused" if !filters.incoming() => status("active") & paused_now(),
        "pending" => status("pending"),
        _ => nothing(),
    };

    dated(wanted, filters)
}

/// The moment a row is sorted and narrowed by: for the author's own side the last change,
/// for followers only what the author can know of anyway.
fn moment(filters: &Filters) -> &'static str {
    match filters.kind.as_str() {
        "followers" => "follows.started_at",
        "requests" => "follows.created_at",
        _ => "follows.updated_at",
    }
}

/// Narrowed to the days given.
fn dated(mut wanted: Condition, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let bound = |date: &str, days: i64| (!date.is_empty()).then(|| day_start(date, days, &filters.zone));
    match bound(&filters.from, 0) {
        Some(Some(from)) => wanted &= col(moment(filters)).ge(from),
        Some(None) => wanted &= nothing(),
        None => {}
    }
    match bound(&filters.to, 1) {
        Some(Some(before)) => wanted &= col(moment(filters)).lt(before),
        Some(None) => wanted &= nothing(),
        None => {}
    }

    wanted
}

pub async fn count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    Follow::query().filter(matching(owner, filters)).count().await
}

/// [`count`] for the screens, kept until a relation or the owner's own choices change.
pub async fn cached_count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    let what = format!("follow-count:{filters:?}");
    let sources = [Source::Own(owner), Source::Graph];

    shared::remember(owner, &what, &sources, shared::NUMBERS_MINUTES, || {
        count(owner, filters)
    })
    .await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: u64,
    pub user_id: u64,
    /// Absent for an author whose profile is closed to the reader by now.
    pub person: Option<PersonSummary>,
    pub status: FollowStatus,
    pub paused: bool,
    pub paused_until: Option<Date>,
    pub since: Option<Timestamp>,
    /// Both follow each other.
    pub mutual: bool,
    pub hide_reposts: bool,
    pub originals_only: bool,
    pub topics: Vec<String>,
    /// What can be chosen, for an active follow of an open profile.
    pub offered: Vec<String>,
}

pub async fn list(owner: u64, filters: &Filters, cursor: Option<String>) -> laravel::Result<Scrolled<Row>> {
    let rows = Follow::query()
        .filter(matching(owner, filters))
        // By name, not the typed column: a cursor refuses one that is optional in the model.
        .order_by(col(moment(filters)).desc())
        .order_by(Follow::id.desc())
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let incoming = filters.incoming();
    let mut items = Vec::new();
    for row in rows.into_items() {
        let other = if incoming { row.follower_id } else { row.followed_id };
        let back = find(
            if incoming { owner } else { other },
            if incoming { other } else { owner },
        )
        .await?
        .is_some_and(|back| back.status == FollowStatus::Active);
        // Whoever follows or asks is named in short whatever their card shows; an author is
        // only while their card is open to the reader.
        let open = incoming || readable(owner, other).await?;
        let person = if open {
            friends::summary(owner, other).await?
        } else {
            None
        };
        let own = !incoming && row.status == FollowStatus::Active;
        let offered = if own && open {
            onboarding::offered_interests()
        } else {
            Vec::new()
        };
        let topics: Vec<String> = serde_json::from_str(&row.topics).unwrap_or_default();
        items.push(Row {
            id: row.id,
            user_id: other,
            person,
            status: row.status,
            paused: !incoming && is_paused(&row),
            paused_until: row.paused_until.filter(|_| !incoming && is_paused(&row)),
            since: row.started_at,
            mutual: back && row.status == FollowStatus::Active,
            hide_reposts: own && row.hide_reposts,
            originals_only: own && row.originals_only,
            topics: if own {
                topics.into_iter().filter(|topic| offered.contains(topic)).collect()
            } else {
                Vec::new()
            },
            offered,
        });
    }

    Ok(Scrolled {
        data: items,
        current: cursor,
        next,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    /// The person's, for the list to tell its rows apart.
    pub id: u64,
    pub person: PersonSummary,
    /// The reader and this person follow each other.
    pub mutual: bool,
}

/// Which list of a profile to show to others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Followers,
    Following,
}

/// The column of the people of one side, and the column that names the owner.
fn columns(side: Side) -> (&'static str, &'static str) {
    match side {
        Side::Followers => ("follows.follower_id", "follows.followed_id"),
        Side::Following => ("follows.followed_id", "follows.follower_id"),
    }
}

/// Which follows of `owner` the `viewer` is shown on one side; `None` when the owner does not
/// share them.
pub async fn shared_with(owner: u64, viewer: u64, side: Side) -> laravel::Result<Option<Condition>> {
    if !policy::may_see_follow_list(owner, Some(viewer)).await? {
        return Ok(None);
    }
    let (mine, theirs) = columns(side);

    Ok(Some(
        col(theirs).eq(owner)
            & col("follows.status").eq("active")
            & around(mine, viewer)
            & (col(mine).eq(viewer) | friends::shown_to(mine, viewer)),
    ))
}

pub async fn shared_count(wanted: Condition) -> laravel::Result<u64> {
    Follow::query().filter(wanted).count().await
}

/// A stretch of somebody's followers or followed authors, narrowed by [`shared_with`].
pub async fn shared_page(
    viewer: u64,
    side: Side,
    wanted: Condition,
    cursor: Option<String>,
) -> laravel::Result<Scrolled<Listed>> {
    let rows = Follow::query()
        .filter(wanted)
        .order_by(col("follows.started_at").desc())
        .order_by(Follow::id.desc())
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let ids: Vec<u64> = rows
        .into_items()
        .iter()
        .map(|row| match side {
            Side::Followers => row.follower_id,
            Side::Following => row.followed_id,
        })
        .collect();
    let mut items = Vec::new();
    for person in friends::summaries(viewer, &ids).await? {
        let mutual = active(viewer, person.id).await?.is_some() && active(person.id, viewer).await?.is_some();
        items.push(Listed {
            id: person.id,
            person,
            mutual,
        });
    }

    Ok(Scrolled {
        data: items,
        current: cursor,
        next,
    })
}

/// Ends what began only because of a friendship: all of an author's, or one friend's. An
/// author whom everybody may follow keeps them as ordinary ones.
pub async fn drop_friendship_follows(author: u64, follower: Option<u64>) -> laravel::Result<()> {
    let open = friends::settings::of(author).await?.follow_policy == FollowPolicy::Open;
    let mut rows = Follow::query().filter(Follow::followed_id.eq(author) & Follow::by_friendship.eq(true));
    if let Some(follower) = follower {
        rows = rows.filter(Follow::follower_id.eq(follower));
    }
    for mut row in rows.get().await?.into_iter() {
        if open {
            update!(row { by_friendship: false }).await?;
        } else {
            row.delete().await?;
        }
    }

    shared::changed(Source::Graph).await?;
    Ok(())
}

pub(crate) async fn on_friendship_ended(one: u64, other: u64) -> laravel::Result<()> {
    drop_friendship_follows(one, Some(other)).await?;
    drop_friendship_follows(other, Some(one)).await
}

/// A block ends following both ways. Lifting it brings nothing back.
pub(crate) async fn sever(one: u64, other: u64) -> laravel::Result<()> {
    unfollow(one, &[other]).await?;
    unfollow(other, &[one]).await?;

    Ok(())
}
