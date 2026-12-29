use laravel::config::queue::{Queue, RedisQueue};
use laravel::config::{self, Env};
use laravel::time::ToSpan;

/// A worker waits on Redis for the next job, so mail leaves as soon as it is queued.
#[config::section]
fn queue(env: &Env) -> Queue {
    let mut queue = Queue::from_env(env);
    queue.add_connection("redis", RedisQueue::from_env(env).block_for(5.seconds()));

    queue
}
