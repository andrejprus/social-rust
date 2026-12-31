//! The counters of a sign-in: sendings from one network, tries of one typed name and failed
//! passwords of one account. Each is a sliding window, in which an entry counts while
//! `now - window < recorded <= now`, and each is changed under a lock, so that two requests never
//! both take its last place. A store that cannot be asked lets nobody in.

use laravel::cache;
use laravel::time::ToSpan;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::config::security::{LoginWindow, SecurityConfig};
use crate::domain::keyed;
use crate::domain::login::LoginIdentifier;
use crate::models::{LoginEvent, User};

/// Attempts on one typed name from one network within a minute.
const BURST_LIMIT: u32 = 5;
const BURST_SECONDS: i64 = 60;
/// How long a password check holds its place in an account's run of failures: longer than the
/// wait for a hashing slot and the hashing itself.
const LEASE_SECONDS: i64 = 60;
const LOCK_SECONDS: i64 = 10;
const WAIT_SECONDS: i64 = 5;
const SECOND: i64 = 1_000_000;

fn now() -> i64 {
    laravel::now().timestamp().as_microsecond()
}

fn key(kind: &str, value: &str) -> laravel::Result<String> {
    Ok(format!(
        "login.{kind}:{}",
        keyed::hex(&format!("login-{kind}:{value}"))?
    ))
}

async fn under_lock<T, F, Fut>(key: &str, work: F) -> laravel::Result<T>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    cache::lock(&format!("{key}:lock"), LOCK_SECONDS.seconds())?
        .block(WAIT_SECONDS.seconds())
        .get(work)
        .await
}

async fn read<T: DeserializeOwned + Default>(key: &str) -> laravel::Result<T> {
    Ok(cache::get::<T>(key).await?.unwrap_or_default())
}

/// The entries of one window.
#[derive(Default, Serialize, Deserialize)]
struct Entries(Vec<i64>);

impl Entries {
    fn prune(&mut self, now: i64, seconds: i64) {
        self.0.retain(|at| *at > now - seconds * SECOND);
    }

    /// The seconds until one more fits; `None` where it fits now. Never fewer than it takes.
    fn wait(&self, limit: u32, now: i64, seconds: i64) -> Option<u64> {
        let over = self.0.len().checked_sub(limit.max(1) as usize)?;
        let mut entries = self.0.clone();
        entries.sort_unstable();
        let left = entries[over] + seconds * SECOND - now;

        Some(u64::try_from(left).unwrap_or(0).div_ceil(SECOND as u64).max(1))
    }
}

fn config() -> (LoginWindow, LoginWindow, LoginWindow) {
    let app = laravel::config();
    let config = app.section::<SecurityConfig>();

    (config.login_source, config.login_input, config.login_failures)
}

/// Counts one sending from a network, whatever becomes of it. `Err` holds the seconds to wait.
pub async fn admit_source(network: &str) -> laravel::Result<Result<(), u64>> {
    let window = config().0;
    let seconds = window.minutes * 60;
    let key = key("source", network)?;

    under_lock(&key, || async {
        let now = now();
        let mut entries: Entries = read(&key).await?;
        entries.prune(now, seconds);
        if let Some(wait) = entries.wait(window.tries, now, seconds) {
            return Ok(Err(wait));
        }
        entries.0.push(now);
        cache::put(&key, &entries, seconds.seconds()).await?;

        Ok(Ok(()))
    })
    .await
}

/// The places a try of a typed name took.
pub struct Typed {
    input: String,
    burst: String,
    at: i64,
}

/// Counts one try of a typed name, before anything is looked up, so that the answer is the same
/// whether an account goes by it. Where either limit is full nothing is counted, and the longer
/// wait is given.
pub async fn admit_input(identifier: &LoginIdentifier, network: &str) -> laravel::Result<Result<Typed, u64>> {
    let window = config().1;
    let seconds = window.minutes * 60;
    let value = format!("{}:{}", identifier.kind(), identifier.key());
    let input = key("input", &value)?;
    let burst = key("burst", &format!("{value}|{network}"))?;

    under_lock(&input, || async {
        let now = now();
        let mut typed: Entries = read(&input).await?;
        let mut recent: Entries = read(&burst).await?;
        typed.prune(now, seconds);
        recent.prune(now, BURST_SECONDS);
        let waits = [
            typed.wait(window.tries, now, seconds),
            recent.wait(BURST_LIMIT, now, BURST_SECONDS),
        ];
        if let Some(wait) = waits.into_iter().flatten().max() {
            return Ok(Err(wait));
        }
        typed.0.push(now);
        recent.0.push(now);
        cache::put(&input, &typed, seconds.seconds()).await?;
        cache::put(&burst, &recent, BURST_SECONDS.seconds()).await?;

        Ok(Ok(Typed {
            input: input.clone(),
            burst: burst.clone(),
            at: now,
        }))
    })
    .await
}

impl Typed {
    /// Gives back what a try took that was never decided, because something of ours failed.
    pub async fn give_back(&self) -> laravel::Result<()> {
        under_lock(&self.input, || async {
            for key in [&self.input, &self.burst] {
                let mut entries: Entries = read(key).await?;
                if let Some(place) = entries.0.iter().position(|at| *at == self.at) {
                    entries.0.remove(place);
                    cache::put(key, &entries, (config().1.minutes * 60).seconds()).await?;
                }
            }

            Ok(())
        })
        .await
    }

    /// A right password ends the minute's count, not the longer one.
    pub async fn end_burst(&self) -> laravel::Result<()> {
        cache::forget(&self.burst).await?;

        Ok(())
    }
}

/// The run of failures of one account, or of one typed name that no account goes by.
#[derive(Default, Serialize, Deserialize)]
struct Run {
    failures: Vec<i64>,
    /// Checks under way: what each sending is known by, and until when it holds its place.
    held: Vec<(String, i64)>,
    /// The latest time given out, so that times never repeat or go back.
    last: i64,
}

impl Run {
    fn stamp(&mut self) -> i64 {
        self.last = now().max(self.last + 1);
        self.last
    }
}

/// Where the run of an account is kept. Both its address and its handle lead here.
pub struct Series {
    key: String,
    /// What the last completed sign-in ended: failures up to then no longer count.
    cleared: i64,
}

impl Series {
    /// The run of `account`, or of the typed name where there is none. Both ask the database the
    /// same question, so that neither takes longer.
    pub async fn of(account: Option<&User>, identifier: &LoginIdentifier) -> laravel::Result<Self> {
        let cleared = LoginEvent::query()
            .filter(LoginEvent::user_id.eq(account.map_or(0, |user| user.id)))
            .filter(LoginEvent::series_mark.is_not_null())
            .latest(LoginEvent::series_mark)
            .first()
            .await?
            .and_then(|event| event.series_mark)
            .unwrap_or(0);
        let key = match account {
            Some(user) => format!("login.series:{}", user.id),
            None => key("series", &format!("{}:{}", identifier.kind(), identifier.key()))?,
        };

        Ok(Self { key, cleared })
    }

    async fn change<T>(&self, change: impl FnOnce(&mut Run) -> T) -> laravel::Result<T> {
        let seconds = config().2.minutes * 60;

        under_lock(&self.key, || async {
            let mut run: Run = read(&self.key).await?;
            let now = now();
            let since = (now - seconds * SECOND).max(self.cleared);
            run.failures.retain(|at| *at > since);
            run.held.retain(|(_, until)| *until > now);
            run.last = run.last.max(self.cleared);
            let result = change(&mut run);
            cache::put(&self.key, &run, seconds.max(LEASE_SECONDS).seconds()).await?;

            Ok(result)
        })
        .await
    }

    /// Takes a place for one password check. `false` where failures and checks under way fill
    /// the run: the password is then not to be compared with the account's.
    pub async fn hold(&self, attempt: &str) -> laravel::Result<bool> {
        let limit = config().2.tries.max(1) as usize;

        self.change(|run| {
            if run.failures.len() + run.held.len() >= limit {
                return false;
            }
            run.held.push((attempt.to_owned(), now() + LEASE_SECONDS * SECOND));

            true
        })
        .await
    }

    /// The check found the password wrong.
    pub async fn fail(&self, attempt: &str) -> laravel::Result<()> {
        self.change(|run| {
            run.held.retain(|(held, _)| held != attempt);
            let at = run.stamp();
            run.failures.push(at);
        })
        .await
    }

    /// Gives the place back without a failure. `false` where it was no longer held, so that what
    /// the check found comes too late to be used.
    pub async fn release(&self, attempt: &str) -> laravel::Result<bool> {
        self.change(|run| {
            let before = run.held.len();
            run.held.retain(|(held, _)| held != attempt);

            before > run.held.len()
        })
        .await
    }
}

/// The time a completed sign-in is marked with. The failures before it are forgiven once the
/// sign-in is stored with it, and not where it is not.
pub async fn mark(user: &User) -> laravel::Result<i64> {
    let series = Series {
        key: format!("login.series:{}", user.id),
        cleared: 0,
    };

    series.change(Run::stamp).await
}
