mod app;
pub mod config;
mod console;
pub mod domain;
pub mod events;
pub mod http;
pub mod listeners;
pub mod mail;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod translations;
// The test harness is optional: the application builds without it.
#[cfg(local_test_harness)]
pub mod testing;

pub use app::{configure, create};
