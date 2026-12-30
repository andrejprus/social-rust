//! The introduction of a new member, one step at a time.

use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::domain::feed::{self, prefs, window};
use crate::domain::posts::audience;
use crate::domain::welcome;
use crate::models::User;

const HOME_TABS: [&str; 4] = ["all", "following", "close", "faves"];

fn invalid(field: &str) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, lang::get!("welcome.bad_choice"));
    errors.into()
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let row = welcome::opened(user.id).await?;
    let viewer = user.id;
    let settings = prefs::settings(user.id).await?;
    let choice = audience::cached_default_choice(user.id).await?;
    let pinnable = crate::domain::navigation::pinnable();

    Ok(inertia::render(
        "Welcome",
        props! {
            "name" => user.first_name.clone(),
            "step" => row.step.clone(),
            "steps" => welcome::STEPS,
            "done" => row.done.split(',').filter(|key| !key.is_empty()).collect::<Vec<_>>(),
            "running" => welcome::running(&row),
            "completed" => row.completed_at.is_some(),
            "tasks" => welcome::tasks(user.id, &row).await?,
            "emptyFeed" => row.empty_feed,
            "returnTo" => row.return_to.clone(),
            "destinations" => welcome::DESTINATIONS.map(|(key, _)| key),
            "homeTab" => settings.tab.clone(),
            "homeTabs" => HOME_TABS,
            "postAudience" => choice.audience,
            "sections" => pinnable,
            "example" => json!({ "name": user.name.clone() }),
            if row.step == "follow" {
                suggestions => inertia::defer(async move || window::suggestions(viewer).await)
                    .group("start")
                    .rescue(),
            }
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Step {
    #[validate(required)]
    step: String,
    /// The step that was gone through on the way.
    passed: Option<String>,
}

pub async fn step(Authenticated(user): Authenticated<User>, Valid(form): Valid<Step>) -> laravel::Result<Redirect> {
    let offered = |key: &str| welcome::STEPS.contains(&key);
    if !offered(&form.step) || form.passed.as_deref().is_some_and(|key| !offered(key)) {
        return Err(invalid("step"));
    }
    welcome::go(user.id, &form.step, form.passed.as_deref()).await?;

    Ok(Redirect::to("/welcome"))
}

pub async fn skip(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    welcome::skip(user.id).await?;

    Ok(Redirect::to("/feed").with("status", lang::get!("flash.welcome_skipped")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Finish {
    #[validate(required)]
    to: String,
}

pub async fn finish(Authenticated(user): Authenticated<User>, Valid(form): Valid<Finish>) -> laravel::Result<Redirect> {
    let path = welcome::finish(user.id, &form.to).await?;

    Ok(Redirect::to(path).with("status", lang::get!("flash.welcome_finished")))
}

pub async fn replay(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    welcome::replay(user.id).await?;

    Ok(Redirect::to("/welcome"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct HomeTab {
    #[validate(required)]
    tab: String,
}

pub async fn home_tab(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<HomeTab>,
) -> laravel::Result<Redirect> {
    if !HOME_TABS.contains(&form.tab.as_str()) || feed::Tab::parse(&form.tab).is_none() {
        return Err(invalid("tab"));
    }
    let mut chosen = prefs::settings(user.id).await?;
    chosen.tab = form.tab;
    // The feed opens on the chosen tab, not on the one last looked at.
    chosen.remember_tab = false;
    if !prefs::save(user.id, chosen).await? {
        return Err(invalid("tab"));
    }

    Ok(Redirect::back())
}

#[laravel::input]
#[validate(authenticated)]
pub struct EmptyFeed {
    #[serde(default)]
    empty: bool,
}

pub async fn empty_feed(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<EmptyFeed>,
) -> laravel::Result<Redirect> {
    welcome::keep_empty(user.id, form.empty).await?;

    Ok(Redirect::back())
}
