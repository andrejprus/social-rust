//! The sources of one's feeds: adding, quieting, ordering and clearing them out.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::json;

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::feed::manage::{self, Length, Muted};
use crate::domain::feed::scope::Scope;
use crate::domain::feed::{audit, window};
use crate::domain::follows::{self, Followed, State};
use crate::domain::posts::view::View;
use crate::domain::privacy::profile::may_see_card;
use crate::domain::profiles::{self, Seen};
use crate::domain::{navigation, onboarding};
use crate::models::User;

#[laravel::query]
pub struct Asked {
    /// An address of this site, to find a source by.
    address: Option<String>,
    preview_kind: Option<String>,
    preview_key: Option<String>,
    /// The two authors to compare.
    first: Option<u64>,
    second: Option<u64>,
}

/// A source somebody is looking at before adding it.
#[derive(Serialize)]
struct Preview {
    /// `author` or `topic`; absent where nothing was found.
    kind: Option<&'static str>,
    key: String,
    name: Option<String>,
    following: bool,
    /// Asked for and not yet approved.
    requested: bool,
    posts: Vec<View>,
}

impl Preview {
    /// One answer for no such source and for one the reader may not see.
    fn unknown() -> Self {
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
async fn named(reader: u64, address: &str) -> laravel::Result<Option<(&'static str, String)>> {
    let Some(path) = own_path(address) else {
        return Ok(None);
    };
    let (path, query) = path.split_once('?').unwrap_or((path.as_str(), ""));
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

async fn preview(reader: u64, kind: &'static str, key: String) -> laravel::Result<Preview> {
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

pub async fn index(Authenticated(user): Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Page> {
    let reader = user.id;
    let found = match (&asked.address, &asked.preview_kind, asked.preview_key) {
        (Some(address), _, _) if !address.trim().is_empty() => Some(match named(reader, address).await? {
            Some((kind, key)) => preview(reader, kind, key).await?,
            None => Preview::unknown(),
        }),
        (_, Some(kind), Some(key)) => Some(match kind.as_str() {
            "author" => preview(reader, "author", key).await?,
            "topic" => preview(reader, "topic", key).await?,
            _ => Preview::unknown(),
        }),
        _ => None,
    };
    let scope = Scope::of(reader).await?;
    let compared = match (asked.first, asked.second) {
        (Some(first), Some(second)) => Some(audit::compare(&scope, first, second).await?),
        _ => None,
    };

    Ok(inertia::render(
        "Feed/Sources",
        props! {
            "follows" => navigation::enabled("friends"),
            "people" => audit::people(&scope).await?,
            "topics" => audit::topics(&scope).await?,
            "returns" => audit::returns(&scope).await?,
            "accidental" => audit::accidental(reader).await?,
            "preview" => found,
            "comparison" => compared.map(|comparison| json!({ "found": comparison })),
            audit => inertia::defer(async move || audit::audit(&Scope::of(reader).await?).await)
                .group("audit")
                .rescue(),
        },
    ))
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// The pages of a switched off friends module do not exist, following included.
fn require_follows() -> laravel::Result<()> {
    if !navigation::enabled("friends") {
        laravel::abort!(404);
    }

    Ok(())
}

#[laravel::input]
#[validate(authenticated)]
pub struct Source {
    kind: String,
    key: String,
    via: Option<String>,
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Source>) -> laravel::Result<Redirect> {
    let via = form.via.unwrap_or_default();
    let message = match form.kind.as_str() {
        "topic" => {
            if !manage::subscribe(user.id, &form.key, &via).await? {
                return Err(invalid("key", lang::get!("feed.unknown_source")));
            }
            lang::get!("flash.topic_followed")
        }
        "author" => {
            require_follows()?;
            ensure_can_publish(&user)?;
            let author = form.key.parse::<u64>().unwrap_or_default();
            match follows::follow_via(user.id, author, &via).await? {
                Followed::Followed => lang::get!("flash.followed"),
                Followed::Requested => lang::get!("flash.follow_requested"),
                Followed::Already => lang::get!("flash.already_following"),
                // The one answer to every refusal, so that no reason is told.
                Followed::Unavailable => return Err(invalid("key", lang::get!("follow.unavailable"))),
            }
        }
        _ => return Err(invalid("kind", lang::get!("feed.unknown_source"))),
    };

    Ok(Redirect::back().with("status", message))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Batch {
    #[serde(default)]
    authors: Vec<u64>,
    #[serde(default)]
    topics: Vec<String>,
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Valid(form): Valid<Batch>) -> laravel::Result<Redirect> {
    let gone = manage::unsubscribe(user.id, &form.authors, &form.topics).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.unfollowed_count", count = gone)))
}

/// Takes back what was added lately from suggestions and sets.
pub async fn undo(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let gone = manage::undo_accidental(user.id).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.unfollowed_count", count = gone)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Faves {
    #[serde(default)]
    authors: Vec<u64>,
}

pub async fn faves(Authenticated(user): Authenticated<User>, Valid(form): Valid<Faves>) -> laravel::Result<Redirect> {
    require_follows()?;
    if !manage::set_faves(user.id, &form.authors).await? {
        return Err(invalid("authors", lang::get!("feed.faves_followed")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.faves_saved")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Mute {
    kind: String,
    key: String,
    tab: String,
    /// `month` or `always`.
    length: String,
    #[serde(default)]
    reason: String,
}

pub async fn mute(Authenticated(user): Authenticated<User>, Valid(form): Valid<Mute>) -> laravel::Result<Redirect> {
    let length = match form.length.as_str() {
        "month" => Length::Month,
        "always" => Length::UntilResumed,
        _ => return Err(invalid("length", lang::get!("feed.unknown_length"))),
    };
    match manage::mute(user.id, &form.kind, &form.key, &form.tab, length, &form.reason).await? {
        Muted::Done => Ok(Redirect::back().with("status", lang::get!("flash.source_hidden"))),
        Muted::NotFound => Err(invalid("key", lang::get!("feed.unknown_source"))),
        Muted::UnknownTab => Err(invalid("tab", lang::get!("feed.unknown_tab"))),
    }
}

pub async fn extend(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !manage::extend(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.source_hidden_longer")))
}

pub async fn resume(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !manage::resume(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.source_shown")))
}
