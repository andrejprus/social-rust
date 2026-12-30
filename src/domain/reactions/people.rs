//! Who reacted, as far as each of them lets the reader know it.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::{Target, counted, prefs, summary_of};
use crate::domain::friends;
use crate::domain::privacy::profile::may_see_card;
use crate::models::{AVATAR_PATH, Profile, User};

pub const PER_PAGE: usize = 20;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reactor {
    pub name: String,
    /// Where their card is the reader's to see.
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub keys: Vec<String>,
    /// A friend of the reader, listed first.
    pub friend: bool,
    pub own: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Listed {
    pub items: Vec<Reactor>,
    /// Where the next page starts.
    pub next: Option<usize>,
    /// Counted but not named. Nothing where numbers are not for this reader.
    pub unnamed: Option<u64>,
    /// `vote` where the list waits for the reader's own reaction.
    pub hidden: Option<&'static str>,
}

/// One page of the people who reacted: the reader, their friends, then others by name. Only
/// those who allow it are named or found by name.
pub async fn page(
    viewer: u64,
    target: &Target,
    key: Option<&str>,
    query: &str,
    from: usize,
) -> laravel::Result<Listed> {
    let summary = summary_of(viewer, target, false).await?;
    // The list would tell the total that is being kept back.
    if summary.hidden == Some("vote") {
        return Ok(Listed {
            hidden: Some("vote"),
            ..Listed::default()
        });
    }
    let rows = counted(viewer, target.kind, &[target.id]).await?;
    let mut keys: HashMap<u64, Vec<String>> = HashMap::new();
    for row in &rows {
        keys.entry(row.user_id)
            .or_default()
            .push(super::token(row.set_id, &row.item_key));
    }
    keys.retain(|_, given| key.is_none_or(|key| given.iter().any(|held| held == key)));
    let ids: Vec<u64> = keys.keys().copied().collect();
    let allowed = prefs::named_to(viewer, &ids).await?;
    let unnamed = summary.counts.is_some().then(|| (ids.len() - allowed.len()) as u64);
    let wanted = query.trim().to_lowercase();
    let users: Vec<User> = User::query()
        .filter(User::id.is_in(allowed.iter().copied().collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .filter(|user| wanted.is_empty() || user.name.to_lowercase().contains(&wanted))
        .collect();
    let mut befriended = HashSet::new();
    for user in &users {
        if friends::are_friends(viewer, user.id).await? {
            befriended.insert(user.id);
        }
    }
    let mut ordered: Vec<&User> = users.iter().collect();
    ordered.sort_by_cached_key(|user| {
        (
            user.id != viewer,
            !befriended.contains(&user.id),
            user.name.to_lowercase(),
            user.id,
        )
    });
    let next = (from + PER_PAGE < ordered.len()).then_some(from + PER_PAGE);
    let shown: Vec<&User> = ordered.into_iter().skip(from).take(PER_PAGE).collect();
    let handles: HashMap<u64, String> = Profile::query()
        .filter(Profile::user_id.is_in(shown.iter().map(|user| user.id).collect::<Vec<_>>()))
        .get()
        .await?
        .iter()
        .map(|profile| (profile.user_id, profile.handle.clone()))
        .collect();
    let mut items = Vec::new();
    for user in shown {
        let card = may_see_card(user, Some(viewer)).await?;
        items.push(Reactor {
            name: user.name.clone(),
            handle: card.then(|| handles.get(&user.id).cloned()).flatten(),
            avatar_url: user
                .avatar
                .as_ref()
                .filter(|_| card)
                .map(|path| format!("{AVATAR_PATH}/{path}")),
            keys: keys.get(&user.id).cloned().unwrap_or_default(),
            friend: befriended.contains(&user.id),
            own: user.id == viewer,
        });
    }

    Ok(Listed {
        items,
        next,
        unnamed,
        hidden: None,
    })
}
