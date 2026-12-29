//! How one's feed opens. The owner's own screen: no address names an account.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::feed::prefs::{self, Settings};
use crate::domain::feed::rank::{self, Ranking};
use crate::domain::feed::ranked;
use crate::domain::feed::scope::Scope;
use crate::models::User;

/// The posts a trial of priorities shows.
const SAMPLES: usize = 8;

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Settings/Feed",
        props! {
            "settings" => prefs::settings(user.id).await?,
            "shares" => rank::SHARES,
            "sessionLimits" => prefs::SESSION_LIMITS,
            "historyDays" => prefs::HISTORY_DAYS,
            "priorities" => prefs::priorities(user.id).await?,
            "levels" => rank::LEVELS,
            "gaps" => rank::GAPS,
            "topicCaps" => rank::TOPIC_CAPS,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Chosen {
    tab: String,
    open_at: String,
    #[serde(default)]
    remember_tab: bool,
    #[serde(default)]
    auto_refresh: bool,
    order_by: String,
    fave_share: i64,
    session_limit: i64,
    #[serde(default)]
    history_private: bool,
    history_days: i64,
    #[serde(default)]
    keys: bool,
}

pub async fn update(Authenticated(user): Authenticated<User>, Valid(form): Valid<Chosen>) -> laravel::Result<Redirect> {
    let chosen = Settings {
        tab: form.tab,
        open_at: form.open_at,
        remember_tab: form.remember_tab,
        auto_refresh: form.auto_refresh,
        order_by: form.order_by,
        fave_share: form.fave_share,
        session_limit: form.session_limit,
        history_private: form.history_private,
        history_days: form.history_days,
        keys: form.keys,
    };
    if !prefs::save(user.id, chosen).await? {
        let mut errors = InvalidInput::new();
        errors.add("tab", lang::get!("feed.unknown_setting"));
        return Err(errors.into());
    }

    Ok(Redirect::back().with("status", lang::get!("flash.feed_saved")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Weights {
    #[serde(default)]
    favourites: i64,
    #[serde(default)]
    long_texts: i64,
    #[serde(default)]
    external_links: i64,
    #[serde(default)]
    old_decay: i64,
    #[serde(default)]
    author_gap: i64,
    #[serde(default)]
    topic_cap: i64,
    #[serde(default)]
    new_authors: bool,
    #[serde(default)]
    rare_sources: bool,
}

impl From<Weights> for Ranking {
    fn from(form: Weights) -> Self {
        Self {
            favourites: form.favourites,
            long_texts: form.long_texts,
            external_links: form.external_links,
            old_decay: form.old_decay,
            author_gap: form.author_gap,
            topic_cap: form.topic_cap,
            new_authors: form.new_authors,
            rare_sources: form.rare_sources,
        }
    }
}

fn not_offered() -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("favourites", lang::get!("feed.unknown_setting"));
    errors.into()
}

pub async fn weights(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Weights>,
) -> laravel::Result<Redirect> {
    if !prefs::prioritise(user.id, form.into()).await? {
        return Err(not_offered());
    }

    Ok(Redirect::back().with("status", lang::get!("flash.priorities_saved")))
}

pub async fn alternative(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Weights>,
) -> laravel::Result<Redirect> {
    if !prefs::keep_alternative(user.id, form.into()).await? {
        return Err(not_offered());
    }

    Ok(Redirect::back().with("status", lang::get!("flash.priorities_kept")))
}

async fn tried(user: u64, ranking: Ranking) -> laravel::Result<Vec<ranked::Sample>> {
    let settings = prefs::settings(user).await?;
    let setup = rank::Setup {
        ranking,
        faves_first: settings.order_by == "faves",
        share: settings.fave_share,
    };

    ranked::samples(&Scope::of(user).await?, setup, SAMPLES).await
}

/// The first places of the feed under priorities that are not saved.
pub async fn preview(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Weights>,
) -> laravel::Result<Json<Value>> {
    let ranking = Ranking::from(form);
    if !ranking.offered() {
        return Err(not_offered());
    }

    Ok(Json(json!({ "first": tried(user.id, ranking).await? })))
}

/// The saved priorities beside the second set.
pub async fn compare(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let priorities = prefs::priorities(user.id).await?;
    let second = tried(user.id, priorities.alternative.unwrap_or_default()).await?;

    Ok(Json(
        json!({ "first": tried(user.id, priorities.saved).await?, "second": second }),
    ))
}

pub async fn undo(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let message = match prefs::undo_priorities(user.id).await? {
        true => lang::get!("flash.priorities_undone"),
        false => lang::get!("flash.priorities_nothing_undone"),
    };

    Ok(Redirect::back().with("status", message))
}

/// Back to weighing nothing; the change can be taken back like any other.
pub async fn reset(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    prefs::prioritise(user.id, Ranking::default()).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.priorities_neutral")))
}
