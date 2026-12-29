//! The set every reader starts with. It lives in code, so that it is there where no seeder ran.

/// The signs in the order they are offered. Their words are `reactions.<key>`.
pub const KEYS: [&str; 6] = ["like", "love", "laugh", "wow", "sad", "insightful"];
/// The number reactions of this set carry.
pub const SET: i64 = 0;
