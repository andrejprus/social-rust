//! A source somebody points at before adding it, told only as far as they may see it.

use serde::Serialize;

use super::scope::Scope;
use super::window;
use crate::domain::follows::{self, State};
use crate::domain::onboarding;
use crate::domain::posts::view::View;
use crate::domain::privacy::profile::may_see_card;
use crate::domain::profiles::{self, Seen};
use crate::models::User;

/// A source somebody is looking at before adding it.
#[derive(Serialize)]
pub struct Preview {
    /// `author` or `topic`; absent where nothing was found.
    pub kind: Option<&'static str>,
    key: String,
    name: Option<String>,
    following: bool,
    /// Asked for and not yet approved.
    requested: bool,
    posts: Vec<View>,
}

impl Preview {
    /// One answer for no such source and for one the reader may not see.
    pub fn unknown() -> Self {
        Self {
            kind: None,
            key: String::new(),
            name: None,
            following: false,
            requested: false,
            posts: Vec::new(),
        }
    }
}

/// The path and query of an address of this site; `None` for any other. Nothing is requested.
fn own_path(address: &str) -> Option<String> {
    let address = address.trim();
    if address.starts_with('/') && !address.starts_with("//") {
        return Some(address.to_owned());
    }
    let host = |url: &str| {
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        rest.split(['/', '?', '#']).next().unwrap_or_default().to_lowercase()
    };
    let own = host(&laravel::config().app.url);
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    if own.is_empty() || host(rest) != own {
        return None;
    }

    Some(
        rest.find('/')
            .map_or_else(|| "/".to_owned(), |at| rest[at..].to_owned()),
    )
}

/// The source an address names, as `(kind, key)`, as far as the reader may see it.
pub async fn named(reader: u64, address: &str) -> laravel::Result<Option<(&'static str, String)>> {
    // A name written as `@name` stands for that person's page.
    let address = match address.trim().strip_prefix('@') {
        Some(handle) => format!("/u/{handle}"),
        None => address.to_owned(),
    };
    let Some(path) = own_path(&address) else {
        return Ok(None);
    };
    // What stands after `#` names a place on the page, not another page.
    let path = path.split('#').next().unwrap_or_default();
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();

    Ok(match parts.as_slice() {
        ["u", handle] => match profiles::seen_at(&handle.to_lowercase(), Some(reader)).await? {
            Some((Seen::Card(_), owner)) if owner != reader => Some(("author", owner.to_string())),
            _ => None,
        },
        ["profiles", id] => match id.parse::<u64>() {
            Ok(id) if id != reader => match User::find(id).await? {
                Some(user) if may_see_card(&user, Some(reader)).await? => Some(("author", id.to_string())),
                _ => None,
            },
            _ => None,
        },
        // The address shown while looking at a topic, or the short one.
        ["feed", "sources"] => {
            let looking = query.split('&').any(|pair| pair == "preview_kind=topic");
            query
                .split('&')
                .find_map(|pair| {
                    pair.strip_prefix("topic=")
                        .or_else(|| pair.strip_prefix("preview_key=").filter(|_| looking))
                })
                .filter(|topic| onboarding::offered_interests().iter().any(|offered| offered == topic))
                .map(|topic| ("topic", topic.to_owned()))
        }
        _ => None,
    })
}

pub async fn preview(reader: u64, kind: &'static str, key: String) -> laravel::Result<Preview> {
    let (name, state) = match kind {
        "author" => {
            let Ok(id) = key.parse::<u64>() else {
                return Ok(Preview::unknown());
            };
            let Some(user) = User::find(id).await? else {
                return Ok(Preview::unknown());
            };
            if !may_see_card(&user, Some(reader)).await? {
                return Ok(Preview::unknown());
            }
            (Some(user.name), follows::state(reader, id).await?)
        }
        _ => {
            if !onboarding::offered_interests().contains(&key) {
                return Ok(Preview::unknown());
            }
            let following = Scope::of(reader).await?.topics.contains(&key);

            (None, if following { State::Active } else { State::None })
        }
    };

    Ok(Preview {
        posts: window::preview(reader, kind, &key).await?,
        kind: Some(kind),
        key,
        name,
        following: state == State::Active,
        requested: state == State::Pending,
    })
}
