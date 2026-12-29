//! Publishing later: the chosen moment, the queue of one author and the dispatcher that sends
//! posts out. A scheduled post is a finished draft that nobody else sees and that is not
//! written on until it is taken off the schedule.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::queue::{Queueable, job};
use laravel::time::{Timestamp, ToSpan, civil, tz};
use serde::Serialize;

use super::audience::{self, ChoiceError, Reach};
use super::content::{self, Block, ContentError};
use super::revisions::{self, About};
use super::{advance, coauthors, expiry, list, mentions, owned, write};
use crate::config::posts::PostsConfig;
use crate::domain::accounts;
use crate::models::{Post, PostPublishRun, PostQueuePause, PostStage, RevisionKind, RunStatus, User};

/// The furthest ahead a post is scheduled, and the most one shift moves.
pub const MAX_DAYS: i64 = 366;
/// The most posts moved in one go.
pub const MAX_BATCH: usize = 100;
/// The minutes waited before each further attempt after a failure; then the post is stuck.
const BACKOFF: [i64; 5] = [1, 5, 15, 60, 240];
/// An attempt that has not ended after this long is taken to have died.
const DEAD_AFTER_MINUTES: i64 = 10;
/// How often a held post is looked at again.
const HELD_MINUTES: i64 = 5;
/// The most posts taken up in one run of the dispatcher.
const BATCH: u64 = 200;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn config() -> (i64, i64) {
    let config = laravel::config();
    let limits = config.section::<PostsConfig>();

    (limits.neighbour_minutes.max(0), limits.skip_after_hours.max(1))
}

/// Which of the two moments is meant when clocks are turned back and an hour comes twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Earlier,
    Later,
}

/// What a date and a time of day in one zone stand for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moment {
    At(Timestamp),
    /// The time comes twice; these are the offsets of the earlier and the later.
    Twice(String, String),
    /// Clocks are turned forward over this time: it never comes.
    Never,
    UnknownZone,
}

pub fn moment(date: civil::Date, time: civil::Time, zone: &str, fold: Option<Fold>) -> Moment {
    let Ok(zone) = tz::TimeZone::get(zone) else {
        return Moment::UnknownZone;
    };
    let found = zone.to_ambiguous_timestamp(date.to_datetime(time));
    let at = match found.offset() {
        tz::AmbiguousOffset::Unambiguous { .. } => found.unambiguous(),
        tz::AmbiguousOffset::Gap { .. } => return Moment::Never,
        tz::AmbiguousOffset::Fold { before, after } => match fold {
            Some(Fold::Earlier) => found.earlier(),
            Some(Fold::Later) => found.later(),
            None => return Moment::Twice(before.to_string(), after.to_string()),
        },
    };

    at.map_or(Moment::Never, Moment::At)
}

/// A moment as the date and time of day it has in `zone`.
pub fn local(at: Timestamp, zone: &str) -> Option<(String, String)> {
    let zoned = at.in_tz(zone).ok()?;

    Some((
        zoned.date().to_string(),
        format!("{:02}:{:02}", zoned.hour(), zoned.minute()),
    ))
}

/// The scheduled posts of `author` within the warning distance of `at`, but for `except`.
pub async fn neighbours(author: u64, at: Timestamp, except: Option<u64>) -> laravel::Result<Vec<Post>> {
    let (distance, _) = config();
    if distance == 0 {
        return Ok(Vec::new());
    }
    let found = Post::query()
        .filter(Post::author_id.eq(author))
        .filter(col("posts.stage").eq("scheduled"))
        .filter(col("posts.scheduled_at").gt(at - distance.minutes()))
        .filter(col("posts.scheduled_at").lt(at + distance.minutes()))
        .order_by(Post::scheduled_at)
        .get()
        .await?;

    Ok(found.into_iter().filter(|post| Some(post.id) != except).collect())
}

/// The next moment from `from` on, and not in the past, that no other scheduled post of the
/// author is near. `from` itself if it is such a moment.
pub async fn free_slot(author: u64, from: Timestamp, except: Option<u64>) -> laravel::Result<Timestamp> {
    let (distance, _) = config();
    let mut at = from.max(now() + 5.minutes());
    // A full queue moves the slot on one neighbour at a time, and not for ever.
    for _ in 0..MAX_BATCH {
        let near = neighbours(author, at, except).await?;
        let Some(last) = near.iter().filter_map(|post| post.scheduled_at).max() else {
            break;
        };
        at = last + distance.minutes();
    }

    Ok(at)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Scheduled {
    /// With the number of other posts close to the chosen time.
    Done(usize),
    NotFound,
    Stale,
    /// The time has passed, or lies too far ahead.
    Past,
    /// The post would end before it goes out.
    AfterEnd,
    TooFar,
    Content(ContentError),
    Audience(ChoiceError),
    Media,
    Widens(Reach),
    Published,
}

async fn forget_runs(post: u64) -> laravel::Result<()> {
    PostPublishRun::query()
        .filter(PostPublishRun::post_id.eq(post))
        .delete()
        .await?;

    Ok(())
}

/// Puts a finished draft on the schedule, or moves a scheduled post to another time. What is
/// checked at publication is checked now too, so that nothing is left to ask when it goes out.
pub async fn schedule(
    author: u64,
    public_id: &str,
    version: i64,
    at: Timestamp,
    zone: &str,
    confirmed: bool,
) -> laravel::Result<Scheduled> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await? else {
            return Ok(Scheduled::NotFound);
        };
        match post.stage {
            PostStage::Draft | PostStage::Shelved | PostStage::Scheduled => {}
            PostStage::Published => return Ok(Scheduled::Published),
            PostStage::Archived | PostStage::Trashed => return Ok(Scheduled::NotFound),
        }
        if post.version != version {
            return Ok(Scheduled::Stale);
        }
        if at <= now() {
            return Ok(Scheduled::Past);
        }
        if at > now() + (MAX_DAYS * 24).hours() {
            return Ok(Scheduled::TooFar);
        }
        if post.expires_at.is_some_and(|end| end <= at) {
            return Ok(Scheduled::AfterEnd);
        }
        let config = laravel::config();
        let limits = config.section::<PostsConfig>();
        let blocks = revisions::blocks_of(&post).await?;
        if let Err(error) = content::check_publishable(&blocks, limits.max_chars, limits.max_images) {
            return Ok(Scheduled::Content(error));
        }
        if !write::pictures_usable(author, &blocks).await? {
            return Ok(Scheduled::Media);
        }
        let choice = audience::stored(&post).await?;
        if let Some(error) = audience::check(author, &choice, &choice).await? {
            return Ok(Scheduled::Audience(error));
        }
        if !confirmed && post.stage != PostStage::Scheduled {
            let limited = crate::domain::privacy::policy::settings(author)
                .await?
                .is_some_and(|settings| settings.limited_mode);
            let usual = audience::default_choice(author).await?.rule(limited);
            let chosen = choice.rule(limited);
            if audience::widens(author, &usual, &chosen).await? {
                return Ok(Scheduled::Widens(audience::reach(author, &chosen).await?));
            }
        }
        if !advance(&mut post, version).await? {
            return Ok(Scheduled::Stale);
        }
        update!(post {
            stage: PostStage::Scheduled,
            scheduled_at: Some(at),
            scheduled_zone: Some(zone.to_owned()),
            schedule_problem: None::<String>,
        })
        .await?;
        forget_runs(post.id).await?;

        Ok(Scheduled::Done(neighbours(author, at, Some(post.id)).await?.len()))
    })
    .await
}

/// Takes a post off the schedule into the drafts again.
async fn back_to_drafts(post: &mut Post, problem: Option<&str>) -> laravel::Result<()> {
    let next = post.version + 1;
    update!(post {
        stage: PostStage::Draft,
        version: next,
        scheduled_at: None::<Timestamp>,
        scheduled_zone: None::<String>,
        schedule_problem: problem.map(str::to_owned),
    })
    .await?;

    Ok(())
}

/// `false` if there is no such post waiting or in the drafts.
pub async fn unschedule(author: u64, public_id: &str) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await? else {
            return Ok(false);
        };
        match post.stage {
            PostStage::Scheduled => {}
            // Sent twice: it is a draft already.
            PostStage::Draft | PostStage::Shelved => return Ok(true),
            _ => return Ok(false),
        }
        back_to_drafts(&mut post, None).await?;
        forget_runs(post.id).await?;

        Ok(true)
    })
    .await
}

/// What keeps a scheduled post from going out right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// The author may not publish: unverified or frozen.
    Author,
    /// The text is no longer publishable.
    Content,
    /// A picture is gone or not ready.
    Media,
    /// The named readers are no longer the author's to name.
    Audience,
    /// A co-author has not approved the text.
    Coauthor,
    /// The end set for the post has passed.
    Ended,
}

impl Hold {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Author => "author",
            Self::Content => "content",
            Self::Media => "media",
            Self::Audience => "audience",
            Self::Coauthor => "coauthor",
            Self::Ended => "ended",
        }
    }
}

/// The checks of the moment of publication: the author's rights and the post as it then is.
async fn hold(post: &Post, blocks: &[Block]) -> laravel::Result<Option<Hold>> {
    let allowed = User::find(post.author_id)
        .await?
        .is_some_and(|author| author.email_verified_at.is_some() && accounts::is_visible(&author));
    if !allowed {
        return Ok(Some(Hold::Author));
    }
    let config = laravel::config();
    let limits = config.section::<PostsConfig>();
    if content::check_publishable(blocks, limits.max_chars, limits.max_images).is_err() {
        return Ok(Some(Hold::Content));
    }
    if !write::pictures_usable(post.author_id, blocks).await? {
        return Ok(Some(Hold::Media));
    }
    let choice = audience::stored(post).await?;
    if audience::check(post.author_id, &choice, &choice).await?.is_some() {
        return Ok(Some(Hold::Audience));
    }
    if expiry::ended(post) {
        return Ok(Some(Hold::Ended));
    }
    if coauthors::waiting(post).await? {
        return Ok(Some(Hold::Coauthor));
    }

    Ok(None)
}

/// Publishes the stored text of a post that has no hold, as the composer would.
async fn send_out(post: &mut Post, mut blocks: Vec<Block>, undo: i64) -> laravel::Result<()> {
    content::merge_duplicates(&mut blocks);
    let next = post.version + 1;
    update!(post { version: next }).await?;
    revisions::append(post, post.author_id, &blocks, RevisionKind::Published, About::default()).await?;
    write::attach(post.id, &blocks).await?;
    mentions::sync(post, &blocks).await?;
    update!(post {
        plain_text: content::plain_text(&blocks)
    })
    .await?;
    write::go_live(post, &blocks, undo).await
}

#[derive(Debug, PartialEq, Eq)]
pub enum Released {
    Done,
    NotFound,
    Held(Hold),
}

/// Sends a scheduled post out before its time, at its author's word.
pub async fn release(author: u64, public_id: &str) -> laravel::Result<Released> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await? else {
            return Ok(Released::NotFound);
        };
        match post.stage {
            // Sent twice.
            PostStage::Published => return Ok(Released::Done),
            PostStage::Scheduled => {}
            _ => return Ok(Released::NotFound),
        }
        let blocks = revisions::blocks_of(&post).await?;
        if let Some(hold) = hold(&post, &blocks).await? {
            return Ok(Released::Held(hold));
        }
        let undo = laravel::config().section::<PostsConfig>().undo_seconds;
        send_out(&mut post, blocks, undo).await?;
        forget_runs(post.id).await?;

        Ok(Released::Done)
    })
    .await
}

/// Moves several scheduled posts by the same interval, all of them or none.
pub async fn shift(author: u64, public_ids: &[String], minutes: i64) -> laravel::Result<bool> {
    if public_ids.is_empty() || public_ids.len() > MAX_BATCH || minutes == 0 || minutes.abs() > MAX_DAYS * 24 * 60 {
        return Ok(false);
    }
    db::transaction(async |_| {
        let mut moved = Vec::new();
        for public_id in public_ids {
            let Some(post) = owned(author, public_id).await? else {
                return Ok(false);
            };
            let (PostStage::Scheduled, Some(at)) = (post.stage, post.scheduled_at) else {
                return Ok(false);
            };
            let at = at + minutes.minutes();
            if at <= now() || at > now() + (MAX_DAYS * 24).hours() || post.expires_at.is_some_and(|end| end <= at) {
                return Ok(false);
            }
            if !moved.iter().any(|(known, _): &(Post, Timestamp)| known.id == post.id) {
                moved.push((post, at));
            }
        }
        for (mut post, at) in moved {
            let next = post.version + 1;
            update!(post {
                version: next,
                scheduled_at: Some(at),
                schedule_problem: None::<String>,
            })
            .await?;
            forget_runs(post.id).await?;
        }

        Ok(true)
    })
    .await
}

pub async fn paused(author: u64) -> laravel::Result<bool> {
    PostQueuePause::query()
        .filter(PostQueuePause::user_id.eq(author))
        .exists()
        .await
}

/// Holds back every scheduled post of the author, or takes the queue up again. Posts that
/// became too late meanwhile go back to the drafts.
pub async fn pause(author: u64, on: bool) -> laravel::Result<()> {
    if !on {
        PostQueuePause::query()
            .filter(PostQueuePause::user_id.eq(author))
            .delete()
            .await?;
    } else if !paused(author).await? {
        let made = create!(PostQueuePause { user_id: author }).await;
        // Two requests at once: one row holds.
        if let Err(error) = made
            && !db::is_unique_violation(&error)
        {
            return Err(error);
        }
    }

    Ok(())
}

/// One row of the author's queue.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queued {
    pub id: String,
    pub excerpt: String,
    pub version: i64,
    pub scheduled_at: Timestamp,
    pub zone: String,
    /// The date and time of day in that zone.
    pub date: String,
    pub time: String,
    /// Why it has not gone out yet, if it is due.
    pub problem: Option<String>,
    /// The dispatcher gave up: the author sends it or takes it back.
    pub stuck: bool,
}

pub async fn queue(author: u64) -> laravel::Result<Vec<Queued>> {
    let posts = Post::query()
        .filter(Post::author_id.eq(author))
        .filter(col("posts.stage").eq("scheduled"))
        .order_by(Post::scheduled_at)
        .order_by(Post::id)
        .limit(MAX_BATCH as u64)
        .get()
        .await?;
    let mut rows = Vec::new();
    for post in posts.into_iter() {
        let Some(at) = post.scheduled_at else { continue };
        let zone = post.scheduled_zone.clone().unwrap_or_else(|| "UTC".to_owned());
        let (date, time) = local(at, &zone).unwrap_or_default();
        let stuck = PostPublishRun::query()
            .filter(PostPublishRun::post_id.eq(post.id))
            .filter(col("post_publish_runs.status").eq(RunStatus::Stuck.as_str()))
            .exists()
            .await?;
        rows.push(Queued {
            id: post.public_id.clone(),
            excerpt: list::excerpt(&post.plain_text),
            version: post.version,
            scheduled_at: at,
            zone,
            date,
            time,
            problem: post.schedule_problem.clone(),
            stuck,
        });
    }

    Ok(rows)
}

/// Sends one scheduled post out, if it is still due and nothing holds it.
#[derive(Queueable)]
pub struct PublishScheduled {
    pub run_id: u64,
}

// The run row decides about further attempts, so the queue makes only one.
#[job(tries = 1)]
impl PublishScheduled {
    async fn handle(self) -> laravel::Result<()> {
        // Claimed once: a job queued again while this one waited finds nothing to do.
        let started = update!(
            PostPublishRun::query()
                .filter(PostPublishRun::id.eq(self.run_id))
                .filter(col("post_publish_runs.status").eq(RunStatus::Queued.as_str())) {
                status: RunStatus::Running,
                updated_at: now(),
            }
        )
        .await?;
        if started == 0 {
            return Ok(());
        }

        attempt(self.run_id).await
    }
}

async fn settle(run: &mut PostPublishRun, status: RunStatus, error: Option<&str>) -> laravel::Result<()> {
    update!(run {
        status: status,
        last_error: error.map(str::to_owned),
        next_try_at: (status == RunStatus::Waiting).then(|| now() + HELD_MINUTES.minutes()),
    })
    .await?;

    Ok(())
}

async fn publish_run(run_id: u64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let Some(mut run) = PostPublishRun::find(run_id).await? else {
            return Ok(());
        };
        if run.status != RunStatus::Running {
            return Ok(());
        }
        let Some(mut post) = Post::find(run.post_id).await? else {
            return Ok(());
        };
        // Moved, taken back or sent by hand meanwhile: nothing is left to do.
        if post.stage != PostStage::Scheduled || post.scheduled_at != Some(run.scheduled_at) {
            return settle(&mut run, RunStatus::Done, None).await;
        }
        if paused(post.author_id).await? {
            return settle(&mut run, RunStatus::Waiting, None).await;
        }
        let blocks = revisions::blocks_of(&post).await?;
        let held = hold(&post, &blocks).await?;
        let (_, late) = config();
        if run.scheduled_at + late.hours() < now() {
            let problem = held.map_or("overdue", Hold::as_str);
            back_to_drafts(&mut post, Some(problem)).await?;
            return settle(&mut run, RunStatus::Skipped, Some(problem)).await;
        }
        if let Some(held) = held {
            update!(post {
                schedule_problem: Some(held.as_str().to_owned()),
            })
            .await?;
            return settle(&mut run, RunStatus::Waiting, Some(held.as_str())).await;
        }
        // Nobody is at the screen to take it back.
        send_out(&mut post, blocks, 0).await?;
        settle(&mut run, RunStatus::Done, None).await
    })
    .await
}

/// One attempt of a claimed run. A failure is kept on the run, to be tried again on its own
/// schedule; nothing of the failed publication is stored.
pub async fn attempt(run_id: u64) -> laravel::Result<()> {
    let Err(error) = publish_run(run_id).await else {
        return Ok(());
    };
    laravel::report(error);
    let Some(mut run) = PostPublishRun::find(run_id).await? else {
        return Ok(());
    };
    let attempts = run.attempts + 1;
    let wait = usize::try_from(run.attempts).ok().and_then(|at| BACKOFF.get(at));
    let status = if wait.is_some() {
        RunStatus::Waiting
    } else {
        RunStatus::Stuck
    };
    update!(run {
        status: status,
        attempts: attempts,
        next_try_at: wait.map(|minutes| now() + minutes.minutes()),
        last_error: Some("failed".to_owned()),
    })
    .await?;
    if let Some(mut post) = Post::find(run.post_id).await? {
        update!(post {
            schedule_problem: Some("failed".to_owned()),
        })
        .await?;
    }

    Ok(())
}

/// Takes up every post that is due, one run for each time of each post, and marks attempts
/// that never ended. Returns how many were queued. Running it twice queues nothing twice.
pub async fn dispatch_due() -> laravel::Result<u64> {
    let dead = PostPublishRun::query()
        .filter(col("post_publish_runs.status").eq(RunStatus::Running.as_str()))
        .filter(col("post_publish_runs.updated_at").lt(now() - DEAD_AFTER_MINUTES.minutes()))
        .get()
        .await?;
    for mut run in dead.into_iter() {
        settle(&mut run, RunStatus::Stuck, Some("stuck")).await?;
        if let Some(mut post) = Post::find(run.post_id).await? {
            update!(post {
                schedule_problem: Some("stuck".to_owned()),
            })
            .await?;
        }
    }

    // A worker that was down or behind has tried nothing yet: the job is asked for again.
    let waited = PostPublishRun::query()
        .filter(col("post_publish_runs.status").eq(RunStatus::Queued.as_str()))
        .filter(col("post_publish_runs.updated_at").lt(now() - DEAD_AFTER_MINUTES.minutes()))
        .limit(BATCH)
        .get()
        .await?;
    for run in waited.into_iter() {
        update!(
            PostPublishRun::query().filter(PostPublishRun::id.eq(run.id)) {
                updated_at: now(),
            }
        )
        .await?;
        PublishScheduled { run_id: run.id }.dispatch().await?;
    }

    let due = Post::query()
        .filter(col("posts.stage").eq("scheduled") & col("posts.scheduled_at").le(now()))
        // The queues of paused authors must not fill the batch and starve everyone else.
        .filter(!col("posts.author_id").is_in(db::table("post_queue_pauses").select(["user_id"])))
        // Held posts and those already with the queue must not fill the batch either.
        .filter(
            !col("posts.id").is_in(db::table("post_publish_runs").select(["post_id"]).filter(
                col("post_publish_runs.status").is_in(vec![
                    RunStatus::Queued.as_str(),
                    RunStatus::Running.as_str(),
                    RunStatus::Stuck.as_str(),
                ]) | col("post_publish_runs.next_try_at").gt(now()),
            )),
        )
        .order_by(Post::scheduled_at)
        .limit(BATCH)
        .get()
        .await?;
    let mut queued = 0;
    for post in due.into_iter() {
        let Some(at) = post.scheduled_at else { continue };
        let run = PostPublishRun::first_or_create(
            PostPublishRun::post_id.eq(post.id) & PostPublishRun::scheduled_at.eq(at),
            create!(PostPublishRun {
                post_id: post.id,
                scheduled_at: at,
                status: RunStatus::Waiting,
            }),
        )
        .await?;
        // Only the caller that takes it from waiting queues the job.
        let claimed = update!(
            PostPublishRun::query()
                .filter(PostPublishRun::id.eq(run.id))
                .filter(col("post_publish_runs.status").eq(RunStatus::Waiting.as_str())) {
                status: RunStatus::Queued,
                updated_at: now(),
            }
        )
        .await?;
        if claimed == 1 {
            PublishScheduled { run_id: run.id }.dispatch().await?;
            queued += 1;
        }
    }

    Ok(queued)
}
