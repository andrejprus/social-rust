//! A profile address somebody pasted, from a message or a scanned code. Only this site's own
//! addresses are read; nothing is ever fetched.

use crate::domain::profiles::{self, Seen};
use crate::models::Profile;

/// What an address points at.
#[derive(Debug, PartialEq, Eq)]
pub enum Target<'a> {
    Handle(&'a str),
    Id(u64),
}

/// Reads `address` against the address of this site. Anything else is `None`.
pub fn parse<'a>(address: &'a str, site: &str) -> Option<Target<'a>> {
    let address = address.trim();
    let bare = |text: &'a str| {
        text.strip_prefix("https://")
            .or_else(|| text.strip_prefix("http://"))
            .unwrap_or(text)
    };
    let authority = site
        .split_once("://")
        .map_or(site, |(_, rest)| rest)
        .trim_end_matches('/');
    let path = if address.starts_with('/') {
        address
    } else {
        let rest = bare(address);
        let (host, path) = rest.split_at(rest.find('/')?);
        // The whole authority has to be ours: no user name before it and no other port.
        if !host.eq_ignore_ascii_case(authority) {
            return None;
        }
        path
    };
    let path = path.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let named = |prefix: &str| {
        path.strip_prefix(prefix)
            .filter(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    };
    if let Some(handle) = named("/u/") {
        return Some(Target::Handle(handle));
    }

    named("/profiles/")?.parse().ok().map(Target::Id)
}

/// The handle behind `address`, if `viewer` may see that profile. A broken, unknown, hidden
/// and blocked address all give the same nothing.
pub async fn open(viewer: u64, address: &str) -> laravel::Result<Option<String>> {
    let site = laravel::config().app.url.clone();
    let profile = match parse(address, &site) {
        Some(Target::Handle(handle)) => Profile::first_where(Profile::handle.eq(handle.to_lowercase())).await?,
        Some(Target::Id(user)) => profiles::find(user).await?,
        None => None,
    };
    let Some(profile) = profile else {
        return Ok(None);
    };

    Ok(match profiles::seen(&profile, Some(viewer)).await? {
        Seen::Card(card) => Some(card.handle),
        _ => None,
    })
}
