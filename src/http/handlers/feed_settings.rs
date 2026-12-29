//! How one's feed opens. The owner's own screen: no address names an account.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::feed::prefs::{self, Settings};
use crate::domain::feed::rank;
use crate::models::User;

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Settings/Feed",
        props! {
            "settings" => prefs::settings(user.id).await?,
            "shares" => rank::SHARES,
            "sessionLimits" => prefs::SESSION_LIMITS,
            "historyDays" => prefs::HISTORY_DAYS,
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
