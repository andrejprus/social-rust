//! Keeping two accounts apart. A block works in both directions; a quiet restriction only
//! changes what its owner is shown. Lifting never deletes the row, so the pause before a new
//! request survives, and whether something still runs is asked of the clock, never left to a
//! scheduled task. Nothing here sends mail, a notification or an event: the other person is
//! never told.

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::config::blocking::BlockingConfig;
use crate::domain::posts::audience;
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, day_start, friends, notifications, profiles};
use crate::models::{BlockMode, Profile, User, UserBlock};

/// A quiet restriction keeps somebody's friend requests out of the list of its owner; later
/// lists leave them out the same way.
pub const QUIET_AVAILABLE: bool = true;

const PER_PAGE: u64 = 20;

/// How long a restriction lasts, chosen from fixed steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Duration {
    Permanent,
    Day,
    Week,
    Month,
}

impl Duration {
    fn hours(self) -> Option<i64> {
        match self {
            Self::Permanent => None,
            Self::Day => Some(24),
            Self::Week => Some(7 * 24),
            Self::Month => Some(30 * 24),
        }
    }
}

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn paused_after(end: Timestamp) -> Timestamp {
    let days = laravel::config().section::<BlockingConfig>().request_pause_days;

    end + (i64::from(days) * 24).hours()
}

/// The rows that still run.
fn active() -> Condition {
    col("user_blocks.lifted_at").is_null()
        & (col("user_blocks.expires_at").is_null() | col("user_blocks.expires_at").gt(now()))
}

fn is_active(row: &UserBlock) -> bool {
    row.lifted_at.is_none() && row.expires_at.is_none_or(|end| end > now())
}

fn directed(blocker: u64, blocked: u64) -> Condition {
    col("user_blocks.blocker_id").eq(blocker) & col("user_blocks.blocked_id").eq(blocked)
}

fn either_way(one: u64, other: u64) -> Condition {
    directed(one, other) | directed(other, one)
}

fn running(mode: BlockMode) -> Condition {
    active() & UserBlock::mode.eq(mode)
}

/// The block `blocker` holds against `blocked` now, if any.
pub async fn blocked_by(blocker: u64, blocked: u64) -> laravel::Result<Option<UserBlock>> {
    UserBlock::query()
        .filter(directed(blocker, blocked) & running(BlockMode::Block))
        .first()
        .await
}

/// Whether a block stands between the two, whoever set it.
pub async fn between(one: u64, other: u64) -> laravel::Result<bool> {
    let block = UserBlock::query()
        .filter(either_way(one, other) & running(BlockMode::Block))
        .first()
        .await?;

    Ok(block.is_some())
}

/// Whether `owner` asked to be shown less of `other`.
pub async fn quieted(owner: u64, other: u64) -> laravel::Result<bool> {
    let quiet = UserBlock::query()
        .filter(directed(owner, other) & running(BlockMode::Quiet))
        .first()
        .await?;

    Ok(quiet.is_some())
}

/// The ids `blocker` has a running block against, as a subquery.
pub fn blocked_ids(blocker: u64) -> db::Builder {
    db::table("user_blocks")
        .select(["blocked_id"])
        .filter(col("user_blocks.blocker_id").eq(blocker) & running(BlockMode::Block))
}

fn blocker_ids(blocked: u64) -> db::Builder {
    db::table("user_blocks")
        .select(["blocker_id"])
        .filter(col("user_blocks.blocked_id").eq(blocked) & running(BlockMode::Block))
}

/// The ids `owner` asked to be shown less of, as a subquery.
pub fn quieted_ids(owner: u64) -> db::Builder {
    db::table("user_blocks")
        .select(["blocked_id"])
        .filter(col("user_blocks.blocker_id").eq(owner) & running(BlockMode::Quiet))
}

/// Everybody `viewer` must not come across, as two subqueries: those they block and those who
/// block them. Every list, search, count, suggestion and widget leaves both out before it
/// counts, sorts or paginates:
/// `.filter(!col("posts.user_id").is_in(mine) & !col("posts.user_id").is_in(theirs))`
pub fn hidden_from(viewer: u64) -> (db::Builder, db::Builder) {
    (blocked_ids(viewer), blocker_ids(viewer))
}

/// Whether a block stands between `viewer` and anybody at all.
pub async fn involves(viewer: u64) -> laravel::Result<bool> {
    let (mine, theirs) = hidden_from(viewer);

    crate::models::User::query()
        .filter(col("users.id").is_in(mine) | col("users.id").is_in(theirs))
        .exists()
        .await
}

/// Until when neither of the two may send the other a request, if such a pause is running.
pub async fn paused_until(one: u64, other: u64) -> laravel::Result<Option<Timestamp>> {
    let rows = UserBlock::query()
        .filter(either_way(one, other))
        .filter(col("user_blocks.request_pause_until").gt(now()))
        .get()
        .await?;

    Ok(rows.iter().filter_map(|row| row.request_pause_until).max())
}

/// Whether `from` may send `to` a friend, follow or message request. The sender is never told
/// which of the two reasons refused it.
pub async fn request_allowed(from: u64, to: u64) -> laravel::Result<bool> {
    Ok(!between(from, to).await? && paused_until(from, to).await?.is_none())
}

/// How content of `author` appears to `viewer` where both take part, such as a shared group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    /// The viewer blocked the author: a stub without the content, which they may open once.
    Placeholder,
    /// The author blocked the viewer: as if it did not exist.
    Absent,
}

pub async fn visibility(viewer: u64, author: u64) -> laravel::Result<Visibility> {
    // The viewer's own block is asked first, so that a block in return is no signal.
    Ok(if blocked_by(viewer, author).await?.is_some() {
        Visibility::Placeholder
    } else if blocked_by(author, viewer).await?.is_some() {
        Visibility::Absent
    } else {
        Visibility::Visible
    })
}

async fn row(owner: u64, id: u64) -> laravel::Result<Option<UserBlock>> {
    UserBlock::query()
        .filter(UserBlock::id.eq(id))
        .filter(UserBlock::blocker_id.eq(owner))
        .first()
        .await
}

async fn row_about(owner: u64, other: u64) -> laravel::Result<Option<UserBlock>> {
    UserBlock::query().filter(directed(owner, other)).first().await
}

/// Whom a report about one of the owner's rows is about, also after their content is hidden.
pub async fn report_subject(owner: u64, id: u64) -> laravel::Result<Option<u64>> {
    Ok(row(owner, id).await?.map(|row| row.blocked_id))
}

/// How somebody is named when a block is asked for.
#[derive(Clone, Copy, Debug)]
pub enum Target<'a> {
    /// From their profile. Only somebody whose card the actor sees, or already restricted.
    Id(u64),
    /// By a handle the actor knows: any account shown to others, whatever it lets them see.
    Handle(&'a str),
}

/// The person about to be restricted.
#[derive(Debug)]
pub struct Candidate {
    pub id: u64,
    /// How the actor may call them: the name if they see the card, else what they had or typed.
    pub label: String,
}

#[derive(Debug)]
pub enum Found {
    Person(Candidate),
    Unknown,
    Yourself,
}

/// A person who blocked the actor is answered exactly like one who merely hides their card.
pub async fn find(actor: u64, target: Target<'_>) -> laravel::Result<Found> {
    let profile = match target {
        Target::Id(id) => profiles::find(id).await?,
        Target::Handle(handle) => {
            let handle = handle.trim().trim_start_matches('@').to_lowercase();
            Profile::first_where(Profile::handle.eq(handle.as_str())).await?
        }
    };
    let Some(profile) = profile else {
        return Ok(Found::Unknown);
    };
    if profile.user_id == actor {
        return Ok(Found::Yourself);
    }
    let user = User::find_or_fail(profile.user_id).await?;
    let existing = row_about(actor, user.id).await?;
    let card = profiles::card_for(&user, &profile, Some(actor)).await?;
    let reachable = match target {
        Target::Id(_) => card.is_some(),
        Target::Handle(_) => accounts::is_visible(&user),
    };
    if existing.is_none() && !reachable {
        return Ok(Found::Unknown);
    }
    let label = card
        .map(|card| card.name)
        .or_else(|| existing.map(|row| row.label))
        .unwrap_or_else(|| format!("@{}", profile.handle));

    Ok(Found::Person(Candidate { id: user.id, label }))
}

pub struct NewBlock {
    pub mode: BlockMode,
    pub duration: Duration,
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Unknown,
    Yourself,
    /// A running block cannot be turned into a quiet restriction.
    UnblockFirst,
}

/// Restricts somebody. Repeating it never adds a second row and never shortens the first.
pub async fn block(actor: u64, target: Target<'_>, new: NewBlock) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Graph, async {
        let person = match find(actor, target).await? {
            Found::Person(person) => person,
            Found::Unknown => return Ok(Outcome::Unknown),
            Found::Yourself => return Ok(Outcome::Yourself),
        };
        let saved = db::transaction(async |_| save(actor, person, new).await).await;

        match saved {
            // The same request arrived twice at once, and the other one stored it.
            Err(error) if db::is_unique_violation(&error) => Ok(Outcome::Done),
            other => other,
        }
    })
    .await
}

async fn save(actor: u64, person: Candidate, new: NewBlock) -> laravel::Result<Outcome> {
    let reason = new
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|reason| !reason.is_empty())
        .map(str::to_owned);
    let starts = now();
    let asked = new.duration.hours().map(|hours| starts + hours.hours());
    match row_about(actor, person.id).await? {
        None => {
            create!(UserBlock {
                blocker_id: actor,
                blocked_id: person.id,
                mode: new.mode,
                label: person.label,
                reason: reason,
                started_at: starts,
                expires_at: asked,
                request_pause_until: asked.filter(|_| new.mode == BlockMode::Block).map(paused_after),
            })
            .await?;
        }
        Some(mut row) => {
            let running = is_active(&row);
            if running && row.mode == BlockMode::Block && new.mode == BlockMode::Quiet {
                return Ok(Outcome::UnblockFirst);
            }
            let again = running && row.mode == new.mode;
            // Asking again never shortens what runs: the later end, and no end at all wins.
            let ends = if again {
                row.expires_at.zip(asked).map(|(kept, wanted)| kept.max(wanted))
            } else {
                asked
            };
            let reason = if again {
                reason.or_else(|| row.reason.clone())
            } else {
                reason
            };
            let started = if again { row.started_at } else { starts };
            let pause = match new.mode {
                BlockMode::Block => ends.map(paused_after),
                BlockMode::Quiet => row.request_pause_until,
            };
            let version = row.version + 1;
            update!(row {
                mode: new.mode,
                label: person.label,
                reason: reason,
                started_at: started,
                expires_at: ends,
                lifted_at: None::<Timestamp>,
                request_pause_until: pause,
                version: version,
            })
            .await?;
        }
    }
    if new.mode == BlockMode::Block {
        sever_ties(actor, person.id).await?;
        audience::revoke_links_of(actor).await?;
        notifications::cancel_between(actor, person.id).await?;
    }

    Ok(Outcome::Done)
}

/// Ends what joins the two, in both directions: follows, pending requests (cancelled, not
/// refused), friendship and circle places. Each module adds its own removal here, and it runs
/// inside the block's transaction.
async fn sever_ties(one: u64, other: u64) -> laravel::Result<()> {
    friends::sever(one, other).await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extension {
    Done,
    NotFound,
    /// Changed since the list was shown.
    Stale,
    /// It ran out in the meantime, and is never silently started again.
    Ended,
}

/// Adds time to a running temporary restriction with one write, so it is never lifted between.
pub async fn extend(actor: u64, id: u64, duration: Duration, version: i64) -> laravel::Result<Extension> {
    shared::then_changed(Source::Graph, async {
        let Some(found) = row(actor, id).await? else {
            return Ok(Extension::NotFound);
        };
        if found.version != version {
            return Ok(Extension::Stale);
        }
        if !is_active(&found) {
            return Ok(Extension::Ended);
        }
        let Some(end) = found.expires_at else {
            return Ok(Extension::Stale);
        };
        let ends = duration.hours().map(|hours| end + hours.hours());
        let pause = match found.mode {
            BlockMode::Block => ends.map(paused_after),
            BlockMode::Quiet => found.request_pause_until,
        };
        let next = version + 1;
        let changed = update!(
            UserBlock::query()
                .filter(UserBlock::id.eq(id) & UserBlock::blocker_id.eq(actor) & UserBlock::version.eq(version))
                .filter(active()) {
                expires_at: ends,
                request_pause_until: pause,
                version: next,
            }
        )
        .await?;
        if changed > 0 {
            return Ok(Extension::Done);
        }

        Ok(match row(actor, id).await? {
            Some(now) if now.version == version => Extension::Ended,
            Some(_) => Extension::Stale,
            None => Extension::NotFound,
        })
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lift {
    Done,
    NotFound,
    /// Unblocking needs the owner to say so twice; a quiet restriction does not.
    NeedsConfirmation,
    /// Already over: nothing to do.
    Ended,
}

/// Lifts a restriction early. Nothing it ended comes back, and after a block the pause starts.
pub async fn lift(actor: u64, id: u64, confirmed: bool) -> laravel::Result<Lift> {
    shared::then_changed(Source::Graph, async {
        let Some(found) = row(actor, id).await? else {
            return Ok(Lift::NotFound);
        };
        if !is_active(&found) {
            return Ok(Lift::Ended);
        }
        if found.mode == BlockMode::Block && !confirmed {
            return Ok(Lift::NeedsConfirmation);
        }
        let pause = match found.mode {
            BlockMode::Block => Some(paused_after(now())),
            BlockMode::Quiet => found.request_pause_until,
        };
        let next = found.version + 1;
        update!(
            UserBlock::query()
                .filter(UserBlock::id.eq(id) & UserBlock::blocker_id.eq(actor))
                .filter(col("user_blocks.lifted_at").is_null()) {
                lifted_at: Some(now()),
                request_pause_until: pause,
                version: next,
            }
        )
        .await?;

        Ok(Lift::Done)
    })
    .await
}

/// What to show of the owner's list. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    pub mode: String,
    pub term: String,
    pub from: String,
    pub to: String,
    /// The reader's time zone, for the two days.
    pub zone: String,
}

fn matching(owner: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let mut wanted = col("user_blocks.blocker_id").eq(owner) & active();
    wanted = match filters.mode.as_str() {
        "" => wanted,
        "block" => wanted & UserBlock::mode.eq(BlockMode::Block),
        "quiet" => wanted & UserBlock::mode.eq(BlockMode::Quiet),
        _ => wanted & nothing(),
    };
    wanted = match filters.term.as_str() {
        "" => wanted,
        "permanent" => wanted & col("user_blocks.expires_at").is_null(),
        "temporary" => wanted & col("user_blocks.expires_at").is_not_null(),
        _ => wanted & nothing(),
    };
    if !filters.from.is_empty() {
        wanted = match day_start(&filters.from, 0, &filters.zone) {
            Some(start) => wanted & col("user_blocks.started_at").ge(start),
            None => wanted & nothing(),
        };
    }
    if !filters.to.is_empty() {
        wanted = match day_start(&filters.to, 1, &filters.zone) {
            Some(end) => wanted & col("user_blocks.started_at").lt(end),
            None => wanted & nothing(),
        };
    }

    wanted
}

/// One row as its owner sees it. Nothing about the other person is read again.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockRow {
    pub id: u64,
    pub name: String,
    pub mode: BlockMode,
    pub reason: Option<String>,
    pub started_at: Timestamp,
    pub ends_at: Option<Timestamp>,
    pub version: i64,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub items: Vec<BlockRow>,
    pub total: u64,
    pub previous: Option<String>,
    pub next: Option<String>,
}

/// The owner's running restrictions, newest first, a page at a time.
pub async fn list(owner: u64, filters: &Filters) -> laravel::Result<Page> {
    let rows: Paginator<UserBlock> = UserBlock::query()
        .filter(matching(owner, filters))
        .order_by(UserBlock::started_at.desc())
        .order_by(UserBlock::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let items = rows
        .into_items()
        .into_iter()
        .map(|row| BlockRow {
            id: row.id,
            name: row.label,
            mode: row.mode,
            reason: row.reason,
            started_at: row.started_at,
            ends_at: row.expires_at,
            version: row.version,
        })
        .collect();

    Ok(Page {
        items,
        total,
        previous,
        next,
    })
}

/// How many of the owner's running restrictions match.
pub async fn count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    UserBlock::query().filter(matching(owner, filters)).count().await
}

/// [`count`] for the screens, kept until a relation or the owner's own choices change.
pub async fn cached_count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    let what = format!("block-count:{filters:?}");
    let sources = [Source::Own(owner), Source::Graph];

    shared::remember(owner, &what, &sources, shared::NUMBERS_MINUTES, || {
        count(owner, filters)
    })
    .await
}
