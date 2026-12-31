//! Argon2id records: which of them are checked at all, and the work itself, which is kept off the
//! threads that serve requests and is done only a few at a time.

use std::sync::LazyLock;
use std::thread;
use std::time::Duration;

pub use argon2::password_hash::phc::PasswordHash as Record;
use argon2::{Argon2, Params, PasswordHasher, PasswordVerifier};
use tokio::sync::Semaphore;
use tokio::task;

/// The costliest record that is checked, so that a stored one cannot make the server spend more.
const MAX_MEMORY_KIB: u32 = 64 * 1024;
const MAX_PASSES: u32 = 5;
const MAX_LANES: u32 = 4;

/// How long one check or hash waits for its turn before the request is given up on.
const MAX_WAIT: Duration = Duration::from_secs(20);

/// One for each core: more at once would only slow each other down. Each holds its memory while it
/// runs.
static SLOTS: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(thread::available_parallelism().map_or(2, |cores| cores.get())));

/// The record in `stored`, if it is Argon2id of the current version within the costs above.
pub fn record(stored: &str) -> Option<Record> {
    let record = Record::new(stored).ok()?;
    if record.algorithm.as_str() != "argon2id" || record.version != Some(19) {
        return None;
    }
    let params = Params::try_from(&record).ok()?;
    let affordable = params.m_cost() <= MAX_MEMORY_KIB && params.t_cost() <= MAX_PASSES && params.p_cost() <= MAX_LANES;

    (affordable && record.salt.is_some() && record.hash.is_some()).then_some(record)
}

/// Whether `password` opens `record`, by the costs written in the record. Slow: only inside `run`.
pub fn matches(password: &str, record: &Record) -> bool {
    Argon2::default().verify_password(password.as_bytes(), record).is_ok()
}

/// Argon2id of version 19 with 19 MiB of memory, 2 passes and 1 lane, which is what the library
/// takes by default, over a new random salt.
pub async fn hash(password: String) -> laravel::Result<String> {
    let record = run(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|record| record.to_string())
    })
    .await??;

    Ok(record)
}

/// Whether the record costs less than a new one would. A record that costs more in any respect is
/// left as it is, so that one server never weakens what another wrote.
pub fn is_below_current(record: &Record) -> bool {
    Params::try_from(record).is_ok_and(|params| {
        let (memory, passes) = (params.m_cost(), params.t_cost());

        memory <= Params::DEFAULT_M_COST
            && passes <= Params::DEFAULT_T_COST
            && (memory, passes) != (Params::DEFAULT_M_COST, Params::DEFAULT_T_COST)
    })
}

/// Takes the time of a check at today's costs, for where there is no record to check against.
/// Slow: only inside `run`.
pub fn spend(password: &str) {
    let mut unused = [0; Params::DEFAULT_OUTPUT_LEN];
    // Only the time matters.
    let _ = Argon2::default().hash_password_into(password.as_bytes(), &[0; 16], &mut unused);
}

/// Runs the slow work of one check or hash where it holds up no request, once one of the few slots
/// is free.
pub async fn run<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> laravel::Result<T> {
    let Ok(slot) = tokio::time::timeout(MAX_WAIT, SLOTS.acquire()).await else {
        return Err(laravel::abort_with(503, laravel::lang::get!("password.unavailable")));
    };
    let slot = slot?;
    // The slot goes with the work, which carries on when the request that asked for it is dropped.
    let done = task::spawn_blocking(move || {
        let _slot = slot;
        work()
    })
    .await?;

    Ok(done)
}
