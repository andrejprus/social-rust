//! Circles: private lists of one's friends. Only their owner is ever told of one, its name or
//! who is on it. Members are friends; a new friend joins the circles that say so and an ended
//! friendship leaves them all. A restricted circle narrows what its members see.
//!
//! Whatever would show somebody more than before needs the owner's explicit agreement.

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::domain::friends::{self, PersonSummary};
use crate::domain::privacy::lists;
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, blocking};
use crate::models::{Circle, CircleAction, CircleChange, CircleColor, CircleMember, CircleSymbol, User};

pub const MAX_CIRCLES: u64 = 50;
/// The most that one action adds, moves or removes.
pub const MAX_BATCH: usize = 500;
const PER_PAGE: u64 = 20;

/// The friends of `owner` who are shown at all: visible accounts with no block either way.
fn reachable(owner: u64) -> Condition {
    let (blocked, blockers) = blocking::hidden_from(owner);

    friends::ids_condition("users.id", owner)
        & accounts::visible()
        & !col("users.id").is_in(blocked)
        & !col("users.id").is_in(blockers)
}

fn members_of(circle: u64) -> db::Builder {
    db::table("circle_members")
        .select(["member_id"])
        .filter(col("circle_members.circle_id").eq(circle))
}

/// Rows whose `column` holds somebody in this circle of `owner`; nobody for a circle that is
/// not the owner's.
pub fn in_circle(column: &str, owner: u64, circle: u64) -> Condition {
    let own = db::table("circles")
        .select(["id"])
        .filter(col("circles.id").eq(circle) & col("circles.owner_id").eq(owner));

    col(column).is_in(
        db::table("circle_members")
            .select(["member_id"])
            .filter(col("circle_members.circle_id").is_in(own)),
    )
}

/// Rows whose `column` holds an owner who keeps `viewer` in a restricted circle.
pub fn restricting(column: &str, viewer: u64) -> Condition {
    let joined = db::table("circle_members")
        .select(["circle_id"])
        .filter(col("circle_members.member_id").eq(viewer));

    col(column).is_in(
        db::table("circles")
            .select(["owner_id"])
            .filter(col("circles.restricted").eq(true) & col("circles.id").is_in(joined)),
    )
}

/// The ids of everybody `owner` keeps in a restricted circle.
pub async fn restricted_members(owner: u64) -> laravel::Result<Vec<u64>> {
    let restricted = db::table("circles")
        .select(["id"])
        .filter(col("circles.owner_id").eq(owner) & col("circles.restricted").eq(true));
    let rows = CircleMember::query()
        .filter(col("circle_members.circle_id").is_in(restricted))
        .get()
        .await?;

    Ok(rows.iter().map(|row| row.member_id).collect())
}

/// The circles of `owner` that `member` is in.
pub async fn containing(owner: u64, member: u64) -> laravel::Result<Vec<Circle>> {
    let joined = db::table("circle_members")
        .select(["circle_id"])
        .filter(col("circle_members.member_id").eq(member));

    Ok(Circle::query()
        .filter(Circle::owner_id.eq(owner))
        .filter(col("circles.id").is_in(joined))
        .order_by(Circle::name)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// The owner's circles, the pinned ones first.
pub async fn of(owner: u64) -> laravel::Result<Vec<Circle>> {
    Ok(Circle::query()
        .filter(Circle::owner_id.eq(owner))
        .order_by(Circle::pinned.desc())
        .order_by(Circle::name)
        .get()
        .await?
        .into_iter()
        .collect())
}

pub async fn find(owner: u64, id: u64) -> laravel::Result<Option<Circle>> {
    Circle::query()
        .filter(Circle::id.eq(id) & Circle::owner_id.eq(owner))
        .first()
        .await
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: u64,
    pub name: String,
    pub color: CircleColor,
    pub symbol: CircleSymbol,
    pub restricted: bool,
    pub include_new_friends: bool,
    pub pinned: bool,
    /// The members who are shown.
    pub count: u64,
}

async fn summary(owner: u64, circle: &Circle) -> laravel::Result<Summary> {
    let count = User::query()
        .filter(reachable(owner))
        .filter(col("users.id").is_in(members_of(circle.id)))
        .count()
        .await?;

    Ok(Summary {
        id: circle.id,
        name: circle.name.clone(),
        color: circle.color,
        symbol: circle.symbol,
        restricted: circle.restricted,
        include_new_friends: circle.include_new_friends,
        pinned: circle.pinned,
        count,
    })
}

pub async fn summaries(owner: u64) -> laravel::Result<Vec<Summary>> {
    let mut all = Vec::new();
    for circle in of(owner).await? {
        all.push(summary(owner, &circle).await?);
    }

    Ok(all)
}

/// The circles the owner keeps at hand.
pub async fn pinned(owner: u64) -> laravel::Result<Vec<Summary>> {
    let mut all = Vec::new();
    for circle in of(owner).await?.iter().filter(|circle| circle.pinned) {
        all.push(summary(owner, circle).await?);
    }

    Ok(all)
}

/// The circles offered where one is chosen to narrow something: empty ones are left out.
pub async fn choices(owner: u64) -> laravel::Result<Vec<Summary>> {
    Ok(summaries(owner)
        .await?
        .into_iter()
        .filter(|circle| circle.count > 0)
        .collect())
}

async fn people(owner: u64, wanted: Condition) -> laravel::Result<Vec<PersonSummary>> {
    let users = User::query()
        .filter(reachable(owner) & wanted)
        .order_by(User::name)
        .order_by(User::id)
        .limit(MAX_BATCH as u64)
        .get()
        .await?;
    let ids: Vec<u64> = users.iter().map(|user| user.id).collect();

    friends::summaries(owner, &ids).await
}

/// The members of one of the owner's circles, by name.
pub async fn members(owner: u64, circle: u64) -> laravel::Result<Vec<PersonSummary>> {
    people(owner, col("users.id").is_in(members_of(circle))).await
}

/// The friends who are not on it.
pub async fn outsiders(owner: u64, circle: u64) -> laravel::Result<Vec<PersonSummary>> {
    people(owner, !col("users.id").is_in(members_of(circle))).await
}

/// Who is on the circle now, for something that keeps the list as it was; nothing for a
/// circle that is not the owner's.
pub async fn snapshot(owner: u64, circle: u64) -> laravel::Result<Option<Vec<u64>>> {
    if find(owner, circle).await?.is_none() {
        return Ok(None);
    }
    let users = User::query()
        .filter(reachable(owner))
        .filter(col("users.id").is_in(members_of(circle)))
        .order_by(User::id)
        .get()
        .await?;

    Ok(Some(users.iter().map(|user| user.id).collect()))
}

/// Which friends to list on the circles screen. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    /// A circle's id, `none` for friends in no circle, or empty for everybody.
    pub circle: String,
    /// `out` lists those who are not on the chosen circle.
    pub membership: String,
}

fn found(owner: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let outside = match filters.membership.as_str() {
        "" => false,
        "out" => true,
        _ => return nothing(),
    };
    let wanted = match filters.circle.as_str() {
        "" => return reachable(owner),
        "none" => {
            let own = db::table("circles")
                .select(["id"])
                .filter(col("circles.owner_id").eq(owner));
            let listed = db::table("circle_members")
                .select(["member_id"])
                .filter(col("circle_members.circle_id").is_in(own));
            !col("users.id").is_in(listed)
        }
        other => match other.parse() {
            Ok(circle) => in_circle("users.id", owner, circle),
            Err(_) => return nothing(),
        },
    };

    reachable(owner) & if outside { !wanted } else { wanted }
}

pub async fn count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    User::query().filter(found(owner, filters)).count().await
}

/// [`count`] for the screens, kept until a relation or the owner's own choices change.
pub async fn cached_count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    let what = format!("circle-count:{filters:?}");
    let sources = [Source::Own(owner), Source::Graph];

    shared::remember(owner, &what, &sources, shared::NUMBERS_MINUTES, || {
        count(owner, filters)
    })
    .await
}

#[derive(Debug, Serialize)]
pub struct FriendCircles {
    pub person: PersonSummary,
    pub circles: Vec<String>,
}

/// A page of friends with the circles each is on.
pub async fn friends_page(owner: u64, filters: &Filters) -> laravel::Result<friends::Page<FriendCircles>> {
    let rows: Paginator<User> = User::query()
        .filter(found(owner, filters))
        .order_by(User::name)
        .order_by(User::id)
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let ids: Vec<u64> = rows.into_items().iter().map(|user| user.id).collect();
    let mut items = Vec::new();
    for person in friends::summaries(owner, &ids).await? {
        let circles = containing(owner, person.id)
            .await?
            .into_iter()
            .map(|circle| circle.name)
            .collect();
        items.push(FriendCircles { person, circles });
    }

    Ok(friends::Page {
        items,
        total,
        previous,
        next,
    })
}

/// What a circle is made of.
#[derive(Clone, Debug)]
pub struct Details {
    pub name: String,
    pub color: CircleColor,
    pub symbol: CircleSymbol,
    pub restricted: bool,
    pub include_new_friends: bool,
    pub pinned: bool,
}

/// What somebody has to agree to before a change is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// New members see what the circle was already given.
    Newcomers,
    /// People see again what a restricted circle kept from them.
    Unrestricts,
}

impl Warning {
    pub fn message(self) -> String {
        match self {
            Self::Newcomers => laravel::lang::get!("circles.confirm_newcomers"),
            Self::Unrestricts => laravel::lang::get!("circles.confirm_unrestrict"),
        }
    }
}

/// How a change of a circle ended. Only `Done` changed anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done(u64),
    /// Not a circle of this owner.
    NotFound,
    NameTaken,
    TooMany,
    Needs(Warning),
}

async fn name_taken(owner: u64, name: &str, apart_from: Option<u64>) -> laravel::Result<bool> {
    let wanted = name.to_lowercase();

    Ok(of(owner)
        .await?
        .iter()
        .any(|circle| Some(circle.id) != apart_from && circle.name.to_lowercase() == wanted))
}

/// A unique violation means the same name arrived twice at once.
fn taken_on_race(outcome: laravel::Result<Outcome>) -> laravel::Result<Outcome> {
    match outcome {
        Err(error) if db::is_unique_violation(&error) => Ok(Outcome::NameTaken),
        other => other,
    }
}

async fn room(owner: u64, name: &str) -> laravel::Result<Option<Outcome>> {
    if Circle::query().filter(Circle::owner_id.eq(owner)).count().await? >= MAX_CIRCLES {
        return Ok(Some(Outcome::TooMany));
    }

    Ok(name_taken(owner, name, None).await?.then_some(Outcome::NameTaken))
}

async fn insert_circle(owner: u64, details: Details) -> laravel::Result<Circle> {
    create!(Circle {
        owner_id: owner,
        name: details.name.trim().to_owned(),
        color: details.color,
        symbol: details.symbol,
        restricted: details.restricted,
        include_new_friends: details.include_new_friends,
        pinned: details.pinned,
    })
    .await
}

pub async fn create(owner: u64, details: Details) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        let created = db::transaction(async |_| {
            if let Some(refused) = room(owner, details.name.trim()).await? {
                return Ok(refused);
            }

            Ok(Outcome::Done(insert_circle(owner, details).await?.id))
        })
        .await;

        taken_on_race(created)
    })
    .await
}

pub async fn update(owner: u64, id: u64, details: Details, confirmed: bool) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        let updated = db::transaction(async |_| {
            let Some(mut circle) = find(owner, id).await? else {
                return Ok(Outcome::NotFound);
            };
            if name_taken(owner, details.name.trim(), Some(id)).await? {
                return Ok(Outcome::NameTaken);
            }
            if !confirmed {
                if circle.restricted && !details.restricted && !members(owner, id).await?.is_empty() {
                    return Ok(Outcome::Needs(Warning::Unrestricts));
                }
                if details.include_new_friends && !circle.include_new_friends && !details.restricted {
                    return Ok(Outcome::Needs(Warning::Newcomers));
                }
            }
            update!(circle {
                name: details.name.trim().to_owned(),
                color: details.color,
                symbol: details.symbol,
                restricted: details.restricted,
                include_new_friends: details.include_new_friends,
                pinned: details.pinned,
            })
            .await?;

            Ok(Outcome::Done(id))
        })
        .await;

        taken_on_race(updated)
    })
    .await
}

fn batch() -> String {
    laravel::str::random(20)
}

async fn membership(circle: u64, member: u64) -> laravel::Result<Option<CircleMember>> {
    CircleMember::query()
        .filter(CircleMember::circle_id.eq(circle) & CircleMember::member_id.eq(member))
        .first()
        .await
}

async fn log(circle: u64, member: u64, action: CircleAction, batch: &str, automatic: bool) -> laravel::Result<()> {
    create!(CircleChange {
        circle_id: circle,
        member_id: member,
        batch: batch,
        action: action,
        automatic: automatic,
    })
    .await?;

    Ok(())
}

/// Puts somebody on a circle and records it; `false` if they were on it already.
async fn put(circle: u64, member: u64, batch: &str, automatic: bool) -> laravel::Result<bool> {
    if membership(circle, member).await?.is_some() {
        return Ok(false);
    }
    create!(CircleMember {
        circle_id: circle,
        member_id: member,
    })
    .await?;
    log(circle, member, CircleAction::Added, batch, automatic).await?;

    Ok(true)
}

/// Takes somebody off a circle and records it; `false` if they were not on it. Whatever the
/// circle kept them out of stays closed to them.
async fn take(circle: &Circle, member: u64, batch: &str, automatic: bool) -> laravel::Result<bool> {
    let Some(row) = membership(circle.id, member).await? else {
        return Ok(false);
    };
    lists::keep_excluded(circle.owner_id, circle.id, member).await?;
    row.delete().await?;
    log(circle.id, member, CircleAction::Removed, batch, automatic).await?;

    Ok(true)
}

/// Those of `ids` who are friends the owner sees, each once.
async fn friends_among(owner: u64, ids: &[u64]) -> laravel::Result<Vec<u64>> {
    let mut ids: Vec<u64> = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    ids.truncate(MAX_BATCH);
    if ids.is_empty() {
        return Ok(ids);
    }
    let users = User::query()
        .filter(reachable(owner) & col("users.id").is_in(ids))
        .get()
        .await?;

    Ok(users.iter().map(|user| user.id).collect())
}

async fn present(circle: u64, ids: &[u64]) -> laravel::Result<Vec<u64>> {
    let mut found = Vec::new();
    for id in ids.iter().take(MAX_BATCH) {
        if membership(circle, *id).await?.is_some() && !found.contains(id) {
            found.push(*id);
        }
    }

    Ok(found)
}

async fn absent(circle: u64, ids: Vec<u64>) -> laravel::Result<Vec<u64>> {
    let mut found = Vec::new();
    for id in ids {
        if membership(circle, id).await?.is_none() {
            found.push(id);
        }
    }

    Ok(found)
}

/// Adds several friends at once. Anybody who is not a friend is left out.
pub async fn add(owner: u64, id: u64, ids: &[u64], confirmed: bool) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        db::transaction(async |_| {
            let Some(circle) = find(owner, id).await? else {
                return Ok(Outcome::NotFound);
            };
            let newcomers = absent(id, friends_among(owner, ids).await?).await?;
            if !newcomers.is_empty() && !circle.restricted && !confirmed {
                return Ok(Outcome::Needs(Warning::Newcomers));
            }
            let batch = batch();
            for member in &newcomers {
                put(id, *member, &batch, false).await?;
            }

            Ok(Outcome::Done(id))
        })
        .await
    })
    .await
}

pub async fn remove(owner: u64, id: u64, ids: &[u64], confirmed: bool) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        db::transaction(async |_| {
            let Some(circle) = find(owner, id).await? else {
                return Ok(Outcome::NotFound);
            };
            let leaving = present(id, ids).await?;
            if circle.restricted && !leaving.is_empty() && !confirmed {
                return Ok(Outcome::Needs(Warning::Unrestricts));
            }
            let batch = batch();
            for member in &leaving {
                take(&circle, *member, &batch, false).await?;
            }

            Ok(Outcome::Done(id))
        })
        .await
    })
    .await
}

/// Moves members from one circle to another, as one action.
pub async fn transfer(owner: u64, from: u64, to: u64, ids: &[u64], confirmed: bool) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        db::transaction(async |_| {
            let (Some(source), Some(target)) = (find(owner, from).await?, find(owner, to).await?) else {
                return Ok(Outcome::NotFound);
            };
            if from == to {
                return Ok(Outcome::Done(to));
            }
            let moving = present(from, ids).await?;
            if !confirmed && !moving.is_empty() && !target.restricted {
                if source.restricted {
                    return Ok(Outcome::Needs(Warning::Unrestricts));
                }
                if !absent(to, moving.clone()).await?.is_empty() {
                    return Ok(Outcome::Needs(Warning::Newcomers));
                }
            }
            let batch = batch();
            for member in &moving {
                // Joining first, so that somebody kept restricted is never free in between.
                put(to, *member, &batch, false).await?;
                take(&source, *member, &batch, false).await?;
            }

            Ok(Outcome::Done(to))
        })
        .await
    })
    .await
}

/// How two circles are turned into a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, laravel::prelude::Enum)]
#[serde(rename_all = "snake_case")]
pub enum Combine {
    /// The members of the first.
    Copy,
    /// Everybody of either, once.
    Union,
    /// Those of the first who are not in the second.
    Difference,
}

/// Makes a new circle from one or two others. `None` for the second is fine only for a copy.
pub async fn combine(
    owner: u64,
    how: Combine,
    first: u64,
    second: Option<u64>,
    name: &str,
) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        let made = db::transaction(async |_| {
            let Some(source) = find(owner, first).await? else {
                return Ok(Outcome::NotFound);
            };
            let mut chosen = snapshot(owner, first).await?.unwrap_or_default();
            if how != Combine::Copy {
                let Some(second) = second else {
                    return Ok(Outcome::NotFound);
                };
                let Some(other) = snapshot(owner, second).await? else {
                    return Ok(Outcome::NotFound);
                };
                match how {
                    Combine::Union => chosen.extend(other),
                    _ => chosen.retain(|id| !other.contains(id)),
                }
            }
            chosen.sort_unstable();
            chosen.dedup();
            if let Some(refused) = room(owner, name.trim()).await? {
                return Ok(refused);
            }
            let circle = insert_circle(
                owner,
                Details {
                    name: name.to_owned(),
                    color: source.color,
                    symbol: source.symbol,
                    restricted: false,
                    include_new_friends: false,
                    pinned: false,
                },
            )
            .await?;
            let batch = batch();
            for member in chosen {
                put(circle.id, member, &batch, false).await?;
            }

            Ok(Outcome::Done(circle.id))
        })
        .await;

        taken_on_race(made)
    })
    .await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    pub only_first: Vec<PersonSummary>,
    pub only_second: Vec<PersonSummary>,
    pub both: Vec<PersonSummary>,
}

/// Two circles side by side; `None` unless both are the owner's.
pub async fn compare(owner: u64, first: u64, second: u64) -> laravel::Result<Option<Compared>> {
    if find(owner, first).await?.is_none() || find(owner, second).await?.is_none() {
        return Ok(None);
    }
    let in_first = || col("users.id").is_in(members_of(first));
    let in_second = || col("users.id").is_in(members_of(second));

    Ok(Some(Compared {
        only_first: people(owner, in_first() & !in_second()).await?,
        only_second: people(owner, in_second() & !in_first()).await?,
        both: people(owner, in_first() & in_second()).await?,
    }))
}

#[derive(Debug, Serialize)]
pub struct ChangeRow {
    pub id: u64,
    /// Absent once the account is hidden or gone from the owner's sight.
    pub person: Option<PersonSummary>,
    pub action: CircleAction,
    pub automatic: bool,
    pub reverted: bool,
    pub at: Timestamp,
}

/// A page of who joined and left, newest first. The circle must be the owner's.
pub async fn history(owner: u64, circle: u64) -> laravel::Result<friends::Page<ChangeRow>> {
    let rows: Paginator<CircleChange> = CircleChange::query()
        .filter(CircleChange::circle_id.eq(circle))
        .order_by(CircleChange::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let rows = rows.into_items();
    let ids: Vec<u64> = rows.iter().map(|row| row.member_id).collect();
    let visible: Vec<u64> = if ids.is_empty() {
        Vec::new()
    } else {
        let (blocked, blockers) = blocking::hidden_from(owner);
        User::query()
            .filter(col("users.id").is_in(ids))
            .filter(accounts::visible())
            .filter(!col("users.id").is_in(blocked))
            .filter(!col("users.id").is_in(blockers))
            .get()
            .await?
            .iter()
            .map(|user| user.id)
            .collect()
    };
    let named = friends::summaries(owner, &visible).await?;
    let items = rows
        .into_iter()
        .map(|row| ChangeRow {
            id: row.id,
            person: named.iter().find(|person| person.id == row.member_id).cloned(),
            action: row.action,
            automatic: row.automatic,
            reverted: row.reverted,
            at: row.created_at,
        })
        .collect();

    Ok(friends::Page {
        items,
        total,
        previous,
        next,
    })
}

/// The newest action of the owner on this circle that can still be taken back.
pub async fn undoable(circle: u64) -> laravel::Result<Option<String>> {
    Ok(CircleChange::query()
        .filter(CircleChange::circle_id.eq(circle))
        .filter(CircleChange::automatic.eq(false))
        .filter(CircleChange::reverted.eq(false))
        .order_by(CircleChange::id.desc())
        .first()
        .await?
        .map(|row| row.batch))
}

/// Takes back the last action on a circle, in every circle it touched. `asked` names it, so
/// that asking twice never takes back the one before. Friendships that ended stay ended.
pub async fn reverse(owner: u64, id: u64, asked: &str, confirmed: bool) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        db::transaction(async |_| {
            if find(owner, id).await?.is_none() {
                return Ok(Outcome::NotFound);
            }
            if undoable(id).await?.as_deref() != Some(asked) {
                return Ok(Outcome::Done(id));
            }
            let changes = CircleChange::query()
                .filter(CircleChange::batch.eq(asked))
                .filter(CircleChange::reverted.eq(false))
                .order_by(CircleChange::id.desc())
                .get()
                .await?;
            let owned = of(owner).await?;
            let circle_of = |id: u64| owned.iter().find(|circle| circle.id == id);
            if !confirmed {
                for change in changes.iter() {
                    let Some(circle) = circle_of(change.circle_id) else {
                        continue;
                    };
                    match change.action {
                        CircleAction::Added if circle.restricted => {
                            return Ok(Outcome::Needs(Warning::Unrestricts));
                        }
                        CircleAction::Removed if !circle.restricted => {
                            return Ok(Outcome::Needs(Warning::Newcomers));
                        }
                        _ => {}
                    }
                }
            }
            let batch = batch();
            // Members are put back before they are taken off, so that a move back through a
            // restricted circle frees nobody in between.
            for action in [CircleAction::Removed, CircleAction::Added] {
                for change in changes.iter().filter(|change| change.action == action) {
                    let Some(circle) = circle_of(change.circle_id) else {
                        continue;
                    };
                    if action == CircleAction::Removed {
                        if !friends_among(owner, &[change.member_id]).await?.is_empty() {
                            put(circle.id, change.member_id, &batch, false).await?;
                        }
                    } else {
                        take(circle, change.member_id, &batch, false).await?;
                    }
                }
            }
            // Neither the action nor its undoing is offered again.
            update!(CircleChange::query().filter(CircleChange::batch.is_in([asked.to_owned(), batch])) {
                reverted: true,
            })
            .await?;

            Ok(Outcome::Done(id))
        })
        .await
    })
    .await
}

/// Where a circle counts, as translation keys.
pub async fn usage(owner: u64, circle: &Circle) -> laravel::Result<Vec<&'static str>> {
    let mut used = Vec::new();
    if circle.restricted {
        used.push("circles.used_restricted");
    }
    if circle.include_new_friends {
        used.push("circles.used_new_friends");
    }
    for subject in lists::used_in(owner, circle.id).await? {
        used.push(match subject.as_str() {
            "friend_list" => "circles.used_friend_list",
            "follow_list" => "circles.used_follow_list",
            "presence" => "circles.used_presence",
            lists::POSTS => "circles.used_posts",
            _ => "circles.used_rule",
        });
    }

    Ok(used)
}

/// Deletes a circle. Rules that name it take `replacement` instead, or lose the permission it
/// gave while keeping its exclusions.
pub async fn delete(owner: u64, id: u64, replacement: Option<u64>, confirmed: bool) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        db::transaction(async |_| {
            let Some(circle) = find(owner, id).await? else {
                return Ok(Outcome::NotFound);
            };
            if let Some(other) = replacement
                && (other == id || find(owner, other).await?.is_none())
            {
                return Ok(Outcome::NotFound);
            }
            if !confirmed {
                if circle.restricted && !members(owner, id).await?.is_empty() {
                    return Ok(Outcome::Needs(Warning::Unrestricts));
                }
                // Whoever only the replacement holds gets what this circle was given.
                if let Some(other) = replacement
                    && !lists::used_in(owner, id).await?.is_empty()
                    && !people(
                        owner,
                        col("users.id").is_in(members_of(other)) & !col("users.id").is_in(members_of(id)),
                    )
                    .await?
                    .is_empty()
                {
                    return Ok(Outcome::Needs(Warning::Newcomers));
                }
            }
            lists::on_list_deleted(owner, id, replacement).await?;
            circle.delete().await?;

            Ok(Outcome::Done(id))
        })
        .await
    })
    .await
}

/// A new friend joins the circles of each that take new friends. Call inside the transaction
/// that made the friendship.
pub(crate) async fn on_friendship_started(one: u64, other: u64) -> laravel::Result<()> {
    for (owner, friend) in [(one, other), (other, one)] {
        let batch = batch();
        for circle in of(owner).await?.iter().filter(|circle| circle.include_new_friends) {
            put(circle.id, friend, &batch, true).await?;
        }
    }

    Ok(())
}

/// An ended friendship leaves every circle of both, in the same transaction.
pub(crate) async fn on_friendship_ended(one: u64, other: u64) -> laravel::Result<()> {
    for (owner, friend) in [(one, other), (other, one)] {
        let batch = batch();
        for circle in containing(owner, friend).await? {
            take(&circle, friend, &batch, true).await?;
        }
    }

    Ok(())
}
