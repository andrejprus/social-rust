//! How one reader reacts, what they see of others, and who sees that a reaction is theirs.

use std::collections::HashMap;

use laravel::model::{create, update};

use super::builtin;
use crate::domain::friends;
use crate::domain::shared::{self, Source};
use crate::models::{Reaction, ReactionPrefs};

/// Who may see that a reaction is one's own.
pub const AUDIENCES: [&str; 3] = ["only_me", "friends", "members"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub preferred: String,
    pub visible_to: String,
    pub show_counts: bool,
    pub hide_until_voted: bool,
    pub animate: bool,
    pub vibrate: bool,
    pub in_activity: bool,
}

/// What an account that chose nothing has: its reactions are named to nobody.
impl Default for Prefs {
    fn default() -> Self {
        Self {
            preferred: builtin::KEYS[0].to_owned(),
            visible_to: AUDIENCES[0].to_owned(),
            show_counts: true,
            hide_until_voted: false,
            animate: true,
            vibrate: false,
            in_activity: false,
        }
    }
}

impl From<&ReactionPrefs> for Prefs {
    fn from(row: &ReactionPrefs) -> Self {
        Self {
            preferred: row.preferred_key.clone(),
            visible_to: row.visible_to.clone(),
            show_counts: row.show_counts,
            hide_until_voted: row.hide_until_voted,
            animate: row.animate,
            vibrate: row.vibrate,
            in_activity: row.in_activity,
        }
    }
}

pub async fn of(user: u64) -> laravel::Result<Prefs> {
    Ok(ReactionPrefs::first_where(ReactionPrefs::user_id.eq(user))
        .await?
        .map_or_else(Prefs::default, |row| Prefs::from(&row)))
}

/// Keeps the choices. `false` for a sign or an audience that is not offered.
pub async fn save(user: u64, prefs: &Prefs) -> laravel::Result<bool> {
    if !builtin::KEYS.contains(&prefs.preferred.as_str()) || !AUDIENCES.contains(&prefs.visible_to.as_str()) {
        return Ok(false);
    }
    let held = ReactionPrefs::first_where(ReactionPrefs::user_id.eq(user)).await?;
    match held {
        Some(mut row) => {
            update!(row {
                preferred_key: prefs.preferred.clone(),
                visible_to: prefs.visible_to.clone(),
                show_counts: prefs.show_counts,
                hide_until_voted: prefs.hide_until_voted,
                animate: prefs.animate,
                vibrate: prefs.vibrate,
                in_activity: prefs.in_activity,
            })
            .await?;
        }
        None => {
            create!(ReactionPrefs {
                user_id: user,
                preferred_key: prefs.preferred.clone(),
                visible_to: prefs.visible_to.clone(),
                show_counts: prefs.show_counts,
                hide_until_voted: prefs.hide_until_voted,
                animate: prefs.animate,
                vibrate: prefs.vibrate,
                in_activity: prefs.in_activity,
            })
            .await?;
        }
    }
    // Whether a post author's sign is told apart follows from this choice.
    shared::changed(Source::Reactions).await?;

    Ok(true)
}

/// Which of `owners` let `viewer` see that a reaction is theirs. The viewer's own always is.
pub async fn named_to(viewer: u64, owners: &[u64]) -> laravel::Result<std::collections::HashSet<u64>> {
    let chosen: HashMap<u64, String> = ReactionPrefs::query()
        .filter(ReactionPrefs::user_id.is_in(owners.to_vec()))
        .get()
        .await?
        .iter()
        .map(|row| (row.user_id, row.visible_to.clone()))
        .collect();
    let mut found = std::collections::HashSet::new();
    for owner in owners.iter().copied() {
        let allowed = owner == viewer
            || match chosen.get(&owner).map(String::as_str) {
                Some("members") => true,
                Some("friends") => friends::are_friends(owner, viewer).await?,
                _ => false,
            };
        if allowed {
            found.insert(owner);
        }
    }

    Ok(found)
}

/// The reactions of `owner` that an activity page may list: none, unless they chose so.
pub async fn public_activity_of(owner: u64) -> laravel::Result<Vec<Reaction>> {
    if !of(owner).await?.in_activity {
        return Ok(Vec::new());
    }

    Ok(Reaction::query()
        .filter(Reaction::user_id.eq(owner))
        .order_by(Reaction::created_at.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .collect())
}
