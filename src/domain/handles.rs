//! Handles, the part of a profile address after `/u/`: what may be one, who may take it,
//! and what happens to the old one. Every write of a handle goes through here.
//!
//! `profiles.handle` is the key: lowercase ASCII under a unique index, so two spellings of
//! one word can never belong to two accounts. `handle_display` keeps the owner's spelling.

use laravel::db;
use laravel::model::{create, update};
use laravel::str::Str;
use laravel::time::{Timestamp, ToSpan};

use crate::config::handles::HandleConfig;
use crate::domain::notifications::{self, About, Kind};
use crate::models::{HandleDispute, HandleHistory, HandleHold, Profile};

pub const MIN_LENGTH: usize = 3;
pub const MAX_LENGTH: usize = 30;

/// First segments of the site's own addresses and names that would read as official.
/// Compared without `_` and `-`, so `log_in` is as reserved as `login`.
const RESERVED: &[&str] = &[
    "about",
    "account",
    "account-recovery",
    "admin",
    "administrator",
    "api",
    "articles",
    "assets",
    "avatars",
    "build",
    "circles",
    "comment-links",
    "comments",
    "consent",
    "discussions",
    "promotion-requests",
    "reaction-items",
    "reaction-sets",
    "reactions",
    "community-rules",
    "confirm-password",
    "contact",
    "cookies",
    "create",
    "dating",
    "design",
    "email",
    "events",
    "feed",
    "starter-sets",
    "threads",
    "followers",
    "following",
    "forgot-password",
    "forum",
    "friends",
    "games",
    "goals",
    "groups",
    "help",
    "home",
    "invitation",
    "presence",
    "welcome",
    "invitations",
    "invite",
    "insights",
    "jobs",
    "journal",
    "learning",
    "login",
    "logout",
    "marketplace",
    "memories",
    "messages",
    "moderator",
    "navigation",
    "notifications",
    "official",
    "onboarding",
    "pages",
    "people",
    "photos",
    "places",
    "plans",
    "polls",
    "posts",
    "privacy",
    "profile",
    "profiles",
    "register",
    "reminders",
    "report",
    "reset-password",
    "root",
    "saved",
    "search",
    "sections",
    "security",
    "services",
    "settings",
    "shops",
    "socialrust",
    "storage",
    "stories",
    "support",
    "system",
    "terms",
    "trips",
    "two-factor-challenge",
    "up",
    "verify-email",
    "videos",
    "wiki",
    "wishlists",
];

/// Characters that split a path or an address, with their look-alikes.
const SEPARATORS: &[char] = &[
    '/', '\\', '.', '?', '#', '%', '\u{2044}', '\u{2215}', '\u{29F8}', '\u{29F9}', '\u{FF0E}', '\u{FF0F}', '\u{FF1F}',
    '\u{FF3C}', '\u{3002}',
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handle {
    /// Lowercase; what is unique and what addresses are built from.
    pub key: String,
    /// As typed.
    pub display: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Length,
    Characters,
    Separator,
    MixedAlphabets,
    Reserved,
    /// Held or reserved by someone else; deliberately not said which.
    Taken,
    Cooldown(Timestamp),
}

impl Rejection {
    pub fn message(&self) -> String {
        match self {
            Self::Length => laravel::lang::get!("handle.length", min = MIN_LENGTH, max = MAX_LENGTH),
            Self::Characters => laravel::lang::get!("handle.characters"),
            Self::Separator => laravel::lang::get!("handle.separator"),
            Self::MixedAlphabets => laravel::lang::get!("handle.mixed_alphabets"),
            Self::Reserved => laravel::lang::get!("handle.reserved"),
            Self::Taken => laravel::lang::get!("validation_rule.handle_taken"),
            Self::Cooldown(until) => {
                laravel::lang::get!("handle.cooldown", date = until.strftime("%Y-%m-%d").to_string())
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Alphabet {
    Latin,
    Greek,
    Cyrillic,
    Armenian,
}

fn alphabet(c: char) -> Option<Alphabet> {
    match c {
        'A'..='Z'
        | 'a'..='z'
        | '\u{00C0}'..='\u{024F}'
        | '\u{1E00}'..='\u{1EFF}'
        | '\u{FF21}'..='\u{FF3A}'
        | '\u{FF41}'..='\u{FF5A}' => c.is_alphabetic().then_some(Alphabet::Latin),
        '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}' => Some(Alphabet::Greek),
        '\u{0400}'..='\u{052F}' | '\u{1C80}'..='\u{1C8F}' | '\u{2DE0}'..='\u{2DFF}' | '\u{A640}'..='\u{A69F}' => {
            Some(Alphabet::Cyrillic)
        }
        '\u{0531}'..='\u{058F}' => Some(Alphabet::Armenian),
        _ => None,
    }
}

/// Whether one word takes letters from alphabets that look alike, as in a Cyrillic `а`
/// inside a Latin word.
pub fn mixes_alphabets(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric()).any(|word| {
        let mut alphabets = word.chars().filter_map(alphabet);
        alphabets
            .next()
            .is_some_and(|first| alphabets.any(|other| other != first))
    })
}

fn is_reserved(key: &str) -> bool {
    let bare = |name: &str| name.replace(['_', '-'], "");
    let key = bare(key);
    RESERVED.iter().any(|name| bare(name) == key)
}

/// Checks the text alone; whether anyone else has it is `is_free`.
pub fn parse(input: &str) -> Result<Handle, Rejection> {
    let display = input.trim();
    if display.contains(SEPARATORS) {
        return Err(Rejection::Separator);
    }
    if mixes_alphabets(display) {
        return Err(Rejection::MixedAlphabets);
    }
    if !display.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(Rejection::Characters);
    }
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&display.len()) {
        return Err(Rejection::Length);
    }
    if display.starts_with('_') {
        return Err(Rejection::Characters);
    }
    let key = display.to_ascii_lowercase();
    if is_reserved(&key) {
        return Err(Rejection::Reserved);
    }

    Ok(Handle {
        key,
        display: display.to_owned(),
    })
}

/// The spelling to show for a profile's handle.
pub fn shown(profile: &Profile) -> String {
    profile.handle_display.clone().unwrap_or_else(|| profile.handle.clone())
}

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn days_from_now(days: u32) -> Timestamp {
    now() + (i64::from(days) * 24).hours()
}

/// Whether nobody but `user` holds `key` or has it reserved.
pub async fn is_free(key: &str, user: u64) -> laravel::Result<bool> {
    let now = now();
    if Profile::first_where(Profile::handle.eq(key))
        .await?
        .is_some_and(|profile| profile.user_id != user)
    {
        return Ok(false);
    }
    let reserved = HandleHistory::query()
        .filter(HandleHistory::handle.eq(key))
        .filter(HandleHistory::user_id.ne(user))
        .filter(HandleHistory::reserved_until.is_null() | HandleHistory::reserved_until.gt(now))
        .first()
        .await?;
    let held = HandleHold::query()
        .filter(HandleHold::handle.eq(key))
        .filter(HandleHold::reserved_until.gt(now))
        .first()
        .await?;

    Ok(reserved.is_none() && held.is_none())
}

/// When `user` may next change their handle, if not yet.
pub async fn next_change_at(user: u64) -> laravel::Result<Option<Timestamp>> {
    let last = HandleHistory::query()
        .filter(HandleHistory::user_id.eq(user))
        .latest(HandleHistory::created_at)
        .first()
        .await?;
    let days = laravel::config().section::<HandleConfig>().cooldown_days;

    Ok(last
        .map(|history| history.created_at + (i64::from(days) * 24).hours())
        .filter(|until| *until > now()))
}

/// Whether `input` could become the handle of `user` right now. Changing nothing but the
/// case is always possible.
pub async fn check(input: &str, user: u64) -> laravel::Result<Result<Handle, Rejection>> {
    let wanted = match parse(input) {
        Ok(wanted) => wanted,
        Err(rejection) => return Ok(Err(rejection)),
    };
    let current = Profile::first_where(Profile::user_id.eq(user)).await?;
    if current.as_ref().is_some_and(|profile| profile.handle == wanted.key) {
        return Ok(Ok(wanted));
    }
    if !is_free(&wanted.key, user).await? {
        return Ok(Err(Rejection::Taken));
    }
    if current.is_some()
        && let Some(until) = next_change_at(user).await?
    {
        return Ok(Err(Rejection::Cooldown(until)));
    }

    Ok(Ok(wanted))
}

/// Gives `profile` the wanted handle. Call inside a transaction, which the unique index
/// backs up against a competing claim. `redirect` keeps the old address forwarding.
pub async fn rename(profile: &mut Profile, wanted: &Handle, redirect: bool) -> laravel::Result<Result<(), Rejection>> {
    if let Err(rejection) = check(&wanted.display, profile.user_id).await? {
        return Ok(Err(rejection));
    }
    let user = profile.user_id;
    if profile.handle != wanted.key {
        // Taking an old handle back ends whatever it was forwarding.
        HandleHistory::query()
            .filter(HandleHistory::user_id.eq(user))
            .filter(HandleHistory::handle.eq(&wanted.key))
            .update()
            .redirect_until(None::<Timestamp>)
            .await?;

        let config = laravel::config();
        let config = config.section::<HandleConfig>();
        create!(HandleHistory {
            user_id: user,
            handle: &profile.handle,
            reserved_until: Some(days_from_now(config.reservation_days)),
            // Never longer than the reservation: a later holder must not inherit it.
            redirect_until: redirect.then(|| days_from_now(config.redirect_days.min(config.reservation_days))),
        })
        .await?;
    }
    update!(profile {
        handle: &wanted.key,
        handle_display: Some(wanted.display.clone()),
    })
    .await?;

    Ok(Ok(()))
}

/// `rename` for the owner of an existing profile, in its own transaction.
pub async fn change(user: u64, input: &str, redirect: bool) -> laravel::Result<Result<Handle, Rejection>> {
    let wanted = match parse(input) {
        Ok(wanted) => wanted,
        Err(rejection) => return Ok(Err(rejection)),
    };
    let changed = db::transaction(async |_| {
        let Some(mut profile) = Profile::first_where(Profile::user_id.eq(user)).await? else {
            return Ok(Err(Rejection::Taken));
        };

        Ok(rename(&mut profile, &wanted, redirect).await?.map(|()| wanted.clone()))
    })
    .await;

    match changed {
        Err(error) if db::is_unique_violation(&error) => Ok(Err(Rejection::Taken)),
        other => other,
    }
}

/// Up to three free handles made from a name.
pub async fn suggest(first: &str, last: &str, user: u64) -> laravel::Result<Vec<String>> {
    let part = |name: &str| {
        name.ascii()
            .to_ascii_lowercase()
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
    };
    let (first, last) = (part(first), part(last));
    let cut = |text: String, length: usize| text.chars().take(length).collect::<String>();
    let mut candidates = Vec::new();
    if !first.is_empty() && !last.is_empty() {
        candidates.push(format!("{first}_{last}"));
        candidates.push(format!("{first}{last}"));
        candidates.push(format!("{}_{last}", cut(first.clone(), 1)));
    }
    let base = if first.is_empty() { last } else { first };
    candidates.push(base.clone());
    let base = if base.is_empty() { "member".to_owned() } else { base };
    for number in [user, user + 100, user + 1000] {
        candidates.push(format!("{}{number}", cut(base.clone(), 20)));
    }

    let mut free: Vec<String> = Vec::new();
    for candidate in candidates {
        let Ok(handle) = parse(&cut(candidate, MAX_LENGTH)) else {
            continue;
        };
        if !free.contains(&handle.key) && is_free(&handle.key, user).await? {
            free.push(handle.key);
        }
        if free.len() == 3 {
            break;
        }
    }

    Ok(free)
}

/// The profile holding `input` now, in any spelling. Former handles never match, so this
/// is the lookup for signing in.
pub async fn find_current(input: &str) -> laravel::Result<Option<Profile>> {
    Profile::first_where(Profile::handle.eq(input.trim().to_ascii_lowercase())).await
}

/// The profile an abandoned handle still forwards to.
pub async fn redirect_target(input: &str) -> laravel::Result<Option<Profile>> {
    if find_current(input).await?.is_some() {
        return Ok(None);
    }
    let Some(history) = HandleHistory::query()
        .filter(HandleHistory::handle.eq(input.trim().to_ascii_lowercase()))
        .filter(HandleHistory::redirect_until.gt(now()))
        .latest(HandleHistory::created_at)
        .first()
        .await?
    else {
        return Ok(None);
    };

    Profile::first_where(Profile::user_id.eq(history.user_id)).await
}

/// The owner's former handles, newest first.
pub async fn history(user: u64) -> laravel::Result<Vec<HandleHistory>> {
    Ok(HandleHistory::query()
        .filter(HandleHistory::user_id.eq(user))
        .latest(HandleHistory::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Stops one old address forwarding; the handle stays reserved. `false` if it is not
/// the user's.
pub async fn cancel_redirect(user: u64, history: u64) -> laravel::Result<bool> {
    let Some(mut entry) = HandleHistory::query()
        .filter(HandleHistory::id.eq(history))
        .filter(HandleHistory::user_id.eq(user))
        .first()
        .await?
    else {
        return Ok(false);
    };
    update!(entry { redirect_until: None }).await?;

    Ok(true)
}

/// Keeps a departing account's handles from passing straight to someone else. Call in the
/// transaction that deletes the account, before deleting it.
pub async fn retire(user: u64) -> laravel::Result<()> {
    let days = laravel::config().section::<HandleConfig>().reservation_days;
    if let Some(profile) = Profile::first_where(Profile::user_id.eq(user)).await? {
        create!(HandleHold {
            handle: &profile.handle,
            reserved_until: days_from_now(days),
        })
        .await?;
    }
    for entry in history(user).await? {
        let until = entry.reserved_until.unwrap_or_else(|| days_from_now(days));
        if until > now() {
            create!(HandleHold {
                handle: &entry.handle,
                reserved_until: until,
            })
            .await?;
        }
    }

    Ok(())
}

pub async fn disputes(user: u64) -> laravel::Result<Vec<HandleDispute>> {
    Ok(HandleDispute::query()
        .filter(HandleDispute::user_id.eq(user))
        .latest(HandleDispute::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Dispute {
    Filed,
    /// One request per person and handle.
    AlreadyFiled,
    /// Nobody else has the handle, so there is nothing to dispute.
    NotTaken,
}

/// Stores a claim for people to review. Nothing about the handle changes.
pub async fn dispute(user: u64, handle: &Handle, brand: &str, details: &str) -> laravel::Result<Dispute> {
    if is_free(&handle.key, user).await? {
        return Ok(Dispute::NotTaken);
    }
    let filed = create!(HandleDispute {
        user_id: user,
        handle: &handle.key,
        brand: brand,
        details: details,
    })
    .await;

    match filed {
        Ok(filed) => {
            let key = format!("dispute:{}", filed.id);
            notifications::security(user, Kind::HandleDisputeFiled, key, About::Dispute(filed.id)).await?;

            Ok(Dispute::Filed)
        }
        Err(error) if db::is_unique_violation(&error) => Ok(Dispute::AlreadyFiled),
        Err(error) => Err(error),
    }
}

/// The address to share and print on the page.
pub fn public_url(handle: &str) -> String {
    laravel::url::to(&format!("/u/{handle}"))
}

/// The address that survives a change of handle.
pub fn permanent_url(user: u64) -> String {
    laravel::url::to(&format!("/profiles/{user}"))
}
