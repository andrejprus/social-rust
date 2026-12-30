//! The introduction a new member is walked through: where they stand in it and what of the
//! first tasks is still open. It is kept with the account, so a new session starts nothing again.

use std::collections::HashSet;

use laravel::db;
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};

use crate::domain::navigation;
use crate::domain::shared::{self, Source};
use crate::models::{Follow, FriendRequest, NavigationPreference, Post, WelcomeState};

pub const STEPS: [&str; 10] = [
    "hello",
    "follow",
    "friendship",
    "privacy",
    "audiences",
    "post",
    "people",
    "profile",
    "sections",
    "support",
];
/// Where the tour can be closed to.
pub const DESTINATIONS: [(&str, &str); 4] = [
    ("feed", "/feed"),
    ("profile", "/profile"),
    ("people", "/people"),
    ("settings", "/settings/profile"),
];

pub async fn find(user: u64) -> laravel::Result<Option<WelcomeState>> {
    WelcomeState::first_where(WelcomeState::user_id.eq(user)).await
}

/// Whether the tour is on: made, not yet finished and not skipped.
pub fn running(row: &WelcomeState) -> bool {
    row.completed_at.is_none() && row.skipped_at.is_none()
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Hint {
    pub running: bool,
    /// Not opened yet, so it is marked as new.
    pub fresh: bool,
    pub empty_feed: bool,
}

/// What the rest of the application shows of the tour.
pub async fn hint(user: u64) -> laravel::Result<Hint> {
    shared::remember(
        user,
        "welcome",
        &[Source::Own(user)],
        shared::CHOICES_MINUTES,
        || async {
            Ok(find(user).await?.map_or_else(Hint::default, |row| Hint {
                running: running(&row),
                fresh: running(&row) && row.opened_at.is_none(),
                empty_feed: row.empty_feed,
            }))
        },
    )
    .await
}

/// The row of `user`, made on first use. The caller says when the cache forgets.
async fn row(user: u64) -> laravel::Result<WelcomeState> {
    if let Some(row) = find(user).await? {
        return Ok(row);
    }
    let created = create!(WelcomeState {
        user_id: user,
        step: STEPS[0],
        done: "",
        return_to: DESTINATIONS[0].0,
    })
    .await;

    match created {
        Err(error) if db::is_unique_violation(&error) => Ok(find(user).await?.expect("just stored")),
        other => other,
    }
}

/// For an account that has just finished its questionnaire.
pub async fn start(user: u64) -> laravel::Result<()> {
    shared::then_changed(Source::Own(user), async { row(user).await.map(|_| ()) }).await
}

pub async fn opened(user: u64) -> laravel::Result<WelcomeState> {
    let mut row = row(user).await?;
    if row.opened_at.is_none() {
        shared::then_changed(Source::Own(user), async {
            update!(row {
                opened_at: Some(laravel::now().timestamp()),
            })
            .await
            .map(|_| ())
        })
        .await?;
    }

    Ok(row)
}

fn done_keys(row: &WelcomeState) -> HashSet<&str> {
    row.done.split(',').filter(|key| !key.is_empty()).collect()
}

/// Goes to `step`, noting `passed` as gone through. Both are offered steps.
pub async fn go(user: u64, step: &str, passed: Option<&str>) -> laravel::Result<()> {
    shared::then_changed(Source::Own(user), async {
        db::transaction(async |_| {
            let mut row = row(user).await?;
            let mut done = done_keys(&row);
            done.extend(passed);
            let done = STEPS
                .iter()
                .filter(|key| done.contains(*key))
                .copied()
                .collect::<Vec<_>>()
                .join(",");
            update!(row {
                step: step.to_owned(),
                done: done,
            })
            .await
            .map(|_| ())
        })
        .await
    })
    .await
}

pub async fn skip(user: u64) -> laravel::Result<()> {
    shared::then_changed(Source::Own(user), async {
        let mut row = row(user).await?;
        update!(row {
            skipped_at: Some(laravel::now().timestamp()),
        })
        .await
        .map(|_| ())
    })
    .await
}

/// Closes the tour; answers the address of the chosen screen.
pub async fn finish(user: u64, destination: &str) -> laravel::Result<&'static str> {
    let (key, path) = DESTINATIONS
        .into_iter()
        .find(|(key, _)| *key == destination)
        .unwrap_or(DESTINATIONS[0]);
    shared::then_changed(Source::Own(user), async {
        let mut row = row(user).await?;
        update!(row {
            completed_at: Some(laravel::now().timestamp()),
            return_to: key.to_owned(),
        })
        .await
        .map(|_| ())
    })
    .await?;

    Ok(path)
}

/// From the beginning, asked for by the member. What was done stays done.
pub async fn replay(user: u64) -> laravel::Result<()> {
    shared::then_changed(Source::Own(user), async {
        let mut row = row(user).await?;
        update!(row {
            step: STEPS[0].to_owned(),
            skipped_at: None::<laravel::time::Timestamp>,
            completed_at: None::<laravel::time::Timestamp>,
        })
        .await
        .map(|_| ())
    })
    .await
}

pub async fn keep_empty(user: u64, empty: bool) -> laravel::Result<()> {
    shared::then_changed(Source::Own(user), async {
        let mut row = row(user).await?;
        update!(row { empty_feed: empty }).await.map(|_| ())
    })
    .await
}

#[derive(Debug, Serialize)]
pub struct Task {
    pub key: &'static str,
    /// `follow`, `write` or `settings`.
    pub action: &'static str,
    pub path: &'static str,
    pub done: bool,
}

/// The first tasks, each done by what is really there, or by having gone through its step where
/// there is nothing to see.
pub async fn tasks(user: u64, row: &WelcomeState) -> laravel::Result<Vec<Task>> {
    let passed = done_keys(row);
    let follows = Follow::query().filter(Follow::follower_id.eq(user)).exists().await?;
    let wrote = Post::query().filter(Post::author_id.eq(user)).exists().await?;
    let asked = FriendRequest::query()
        .filter(FriendRequest::requester_id.eq(user))
        .exists()
        .await?;
    let pinned = NavigationPreference::first_where(NavigationPreference::user_id.eq(user))
        .await?
        .is_some_and(|stored| !navigation::known_pins(stored.pinned.split(',')).is_empty());
    let task = |key, action, path, done| Task {
        key,
        action,
        path,
        done,
    };

    Ok(vec![
        task("follow", "follow", "/people", follows),
        task("people", "follow", "/people", asked),
        task("post", "write", "/posts/create?audience=only_me", wrote),
        task("privacy", "settings", "/settings/privacy", passed.contains("privacy")),
        task("sections", "settings", "/sections", pinned),
    ])
}
