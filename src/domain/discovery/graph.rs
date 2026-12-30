//! Friends of friends, only as far as the viewer could already learn of them from a friend
//! list that is open to them.

use std::collections::BTreeMap;

use laravel::db::col;

use crate::domain::privacy::policy;
use crate::domain::{accounts, friends};
use crate::models::{Friendship, User};

/// The most candidates whose lists are asked about.
const CANDIDATES: usize = 500;

/// Everybody who is not yet `viewer`'s friend, with those of the viewer's friends the viewer
/// may know they share. A link counts where the candidate's list is open to the viewer, or the
/// friend's list is open and not narrowed to shared friends.
pub async fn visible_links(viewer: u64) -> laravel::Result<BTreeMap<u64, Vec<u64>>> {
    let mine: Vec<u64> = User::query()
        .filter(friends::ids_condition("users.id", viewer) & accounts::visible())
        .get()
        .await?
        .iter()
        .map(|user| user.id)
        .collect();
    let mut links: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    if mine.is_empty() {
        return Ok(links);
    }
    let rows = Friendship::query()
        .filter(col("friendships.min_user_id").is_in(mine.clone()) | col("friendships.max_user_id").is_in(mine.clone()))
        .get()
        .await?;
    for row in rows.iter() {
        for (friend, other) in [(row.min_user_id, row.max_user_id), (row.max_user_id, row.min_user_id)] {
            if other != viewer && mine.contains(&friend) && !mine.contains(&other) {
                links.entry(other).or_default().push(friend);
            }
        }
    }

    let mut open_friends = Vec::new();
    for friend in mine {
        if policy::may_see_friend_list(friend, Some(viewer)).await? && !policy::friend_list_mutual_only(friend).await? {
            open_friends.push(friend);
        }
    }
    let mut shown = BTreeMap::new();
    for (other, shared) in links.into_iter().take(CANDIDATES) {
        let seen = if policy::may_see_friend_list(other, Some(viewer)).await? {
            shared
        } else {
            shared
                .into_iter()
                .filter(|friend| open_friends.contains(friend))
                .collect()
        };
        if !seen.is_empty() {
            shown.insert(other, seen);
        }
    }

    Ok(shown)
}
