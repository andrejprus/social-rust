//! The sources of one's feeds: adding, quieting, ordering and clearing them out.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::feed::manage::{self, Length, Muted};
use crate::domain::feed::scope::Scope;
use crate::domain::feed::{audit, source};
use crate::domain::follows::{self, Followed};
use crate::domain::navigation;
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

pub async fn index(Authenticated(user): Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Page> {
    let reader = user.id;
    let found = match (&asked.address, &asked.preview_kind, asked.preview_key) {
        (Some(address), _, _) if !address.trim().is_empty() => Some(match source::named(reader, address).await? {
            Some((kind, key)) => source::preview(reader, kind, key).await?,
            None => source::Preview::unknown(),
        }),
        (_, Some(kind), Some(key)) => Some(match kind.as_str() {
            "author" => source::preview(reader, "author", key).await?,
            "topic" => source::preview(reader, "topic", key).await?,
            _ => source::Preview::unknown(),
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
