pub mod accounts;
pub mod blocking;
mod cors;
mod database;
pub mod discussions;
mod filesystems;
pub mod friends;
pub mod handles;
pub mod invitations;
pub mod navigation;
pub mod notifications;
pub mod onboarding;
pub mod passwords;
pub mod posts;
mod queue;
pub mod reaction_sets;
pub mod registration;
pub mod security;
pub mod services;
pub mod ssr;
pub mod verification;

/// Email addresses from one setting that lists them with commas.
fn email_list(listed: Option<&str>) -> Vec<String> {
    listed
        .unwrap_or_default()
        .split(',')
        .map(|email| email.trim().to_lowercase())
        .filter(|email| !email.is_empty())
        .collect()
}
