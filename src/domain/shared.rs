//! What the processes of the application share through the cache store: values that can be read
//! again from SQLite, and locks against doing one thing twice at the same time.
//!
//! A cached value is kept for one viewer under the stamps of what it was read from. Changing a
//! source gives it a new stamp after the commit, so nothing read before is found again. Who may
//! see what is never kept here: that is asked of SQLite every time.

use std::future::Future;

use laravel::time::ToSpan;
use laravel::{cache, db, str};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// How long an account's own choices are kept.
pub const CHOICES_MINUTES: i64 = 10;
/// How long a number is kept that also depends on what no stamp follows, such as an account
/// being frozen.
pub const NUMBERS_MINUTES: i64 = 1;
/// A stamp outlives every value read under it.
const STAMP_HOURS: i64 = 24;
/// How long a caller waits for another to finish the same thing.
const WAIT_SECONDS: i64 = 5;

/// The viewer of a value that is the same for everyone.
pub const EVERYONE: u64 = 0;

/// What a cached value was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// What one account keeps for itself: its own requests change it.
    Own(u64),
    /// The events one account is told of: whatever others do may add one.
    Inbox(u64),
    /// What the views of an author's posts add up to.
    Insights(u64),
    /// Who is tied to whom, and who is kept apart from whom.
    Graph,
    Reactions,
    /// The sets of signs and the posts they are given to.
    ReactionSets,
    Polls,
    /// What was read from linked pages and said about them.
    Cards,
}

impl Source {
    fn key(self) -> String {
        match self {
            Self::Own(user) => format!("stamp:own:{user}"),
            Self::Inbox(user) => format!("stamp:inbox:{user}"),
            Self::Insights(user) => format!("stamp:insights:{user}"),
            Self::Graph => "stamp:graph".to_owned(),
            Self::Reactions => "stamp:reactions".to_owned(),
            Self::ReactionSets => "stamp:reaction-sets".to_owned(),
            Self::Polls => "stamp:polls".to_owned(),
            Self::Cards => "stamp:cards".to_owned(),
        }
    }
}

/// Everything read from `source` is read again. Inside a transaction this waits for the commit,
/// so that nobody fills the cache with what is about to be replaced.
pub async fn changed(source: Source) -> laravel::Result<()> {
    db::after_commit(move || async move { cache::put(&source.key(), str::random(8), STAMP_HOURS.hours()).await }).await
}

/// Runs a write and then says its source changed, whatever came of it: a refused one may
/// have stored a part.
pub async fn then_changed<T>(source: Source, write: impl Future<Output = laravel::Result<T>>) -> laravel::Result<T> {
    let done = write.await;
    changed(source).await?;

    done
}

/// The value `what` as `viewer` reads it, from the cache while its sources stand. Not to be
/// called inside a transaction, which must not wait on the network.
pub async fn remember<T, F, Fut>(
    viewer: u64,
    what: &str,
    sources: &[Source],
    minutes: i64,
    load: F,
) -> laravel::Result<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    let mut key = format!("read:{viewer}:{what}");
    for source in sources {
        // The stamp is taken before the value is read: a change in between leaves this entry
        // under a stamp that nobody asks for any more.
        let stamp: Option<String> = cache::get(&source.key()).await?;
        key.push(':');
        key.push_str(stamp.as_deref().unwrap_or("0"));
    }
    // A value an earlier build stored in another shape counts as missing.
    if let Ok(Some(value)) = cache::get::<T>(&key).await {
        return Ok(value);
    }
    let value = load().await?;
    cache::put(&key, &value, minutes.minutes()).await?;

    Ok(value)
}

/// Runs `work` with nobody else running the same `name`, waiting a short while for one who is.
/// SQLite still decides the outcome. Fails with `LockTimeout`, answered as 423.
pub async fn in_turn<T, F, Fut>(name: &str, seconds: i64, work: F) -> laravel::Result<T>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    cache::lock(&format!("turn:{name}"), seconds.seconds())?
        .block(WAIT_SECONDS.seconds())
        .get(work)
        .await
}

/// Runs `work` only if nobody else is running the same `name`; `None` where somebody is.
pub async fn alone<T, F, Fut>(name: &str, seconds: i64, work: F) -> laravel::Result<Option<T>>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    cache::lock(&format!("alone:{name}"), seconds.seconds())?
        .get(work)
        .await
}
