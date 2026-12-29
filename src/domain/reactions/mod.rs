//! Reactions to posts and replies. A target is found through the same rules that show it, and
//! every number and name is worked out for the one reader who asks: reactions of people kept
//! apart from them or gone from the portal are not there, and whoever chose not to see
//! numbers is sent none.

pub mod builtin;
pub mod people;
pub mod prefs;

use std::collections::{HashMap, HashSet};

use laravel::db::{self, col};
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};

use crate::domain::accounts;
use crate::domain::comments::{self, blocked_with};
use crate::domain::shared::{self, Source};
use crate::models::{Comment, Reaction, User};

pub use prefs::Prefs;

pub const POST: &str = "post";
pub const COMMENT: &str = "comment";
/// The slot of a reader's one reaction.
const SINGLE: &str = "one";

/// Something the reader may see and so may react to.
#[derive(Clone, Debug)]
pub struct Target {
    pub kind: &'static str,
    pub id: u64,
    /// The post it is, or stands under.
    pub post: u64,
}

/// `None` for a post or reply the reader is not shown now.
pub async fn target(viewer: u64, kind: &str, key: &str) -> laravel::Result<Option<Target>> {
    match kind {
        POST => {
            let Some(access) = comments::access(viewer, key).await? else {
                return Ok(None);
            };
            let apart = access.blocked.contains(&access.post.author_id);

            Ok((!apart).then_some(Target {
                kind: POST,
                id: access.post.id,
                post: access.post.id,
            }))
        }
        COMMENT => {
            let Ok(id) = key.parse() else {
                return Ok(None);
            };

            Ok(comments::find(viewer, id).await?.map(|(access, comment)| Target {
                kind: COMMENT,
                id: comment.id,
                post: access.post.id,
            }))
        }
        _ => Ok(None),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Count {
    pub key: String,
    pub count: u64,
}

/// The reactions to one target as one reader is told them.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// The reader's own signs.
    pub mine: Vec<String>,
    /// The signs given, the most used first. Nothing where numbers are not for this reader.
    pub counts: Option<Vec<Count>>,
    /// Different people among them.
    pub people: Option<u64>,
    /// Signs in all.
    pub marks: Option<u64>,
    /// `choice` or `vote` where numbers are withheld.
    pub hidden: Option<&'static str>,
    /// Several signs may be given at once.
    pub multiple: bool,
    /// The sign a single tap gives.
    pub quick: String,
    pub animate: bool,
    pub vibrate: bool,
}

/// The reactions to these targets that count for this reader: nobody kept apart from them,
/// and nobody who is gone.
pub(super) async fn counted(viewer: u64, kind: &str, ids: &[u64]) -> laravel::Result<Vec<Reaction>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let found: Vec<Reaction> = Reaction::query()
        .filter(Reaction::target_type.eq(kind))
        .filter(Reaction::target_id.is_in(ids.to_vec()))
        .order_by(Reaction::id)
        .get()
        .await?
        .into_iter()
        .collect();
    if found.is_empty() {
        return Ok(found);
    }
    let blocked = blocked_with(viewer).await?;
    let authors: HashSet<u64> = found.iter().map(|row| row.user_id).collect();
    let open: HashSet<u64> = User::query()
        .filter(User::id.is_in(authors.into_iter().collect::<Vec<_>>()))
        .filter(accounts::visible())
        .get()
        .await?
        .iter()
        .map(|user| user.id)
        .collect();

    Ok(found
        .into_iter()
        .filter(|row| row.user_id == viewer || (open.contains(&row.user_id) && !blocked.contains(&row.user_id)))
        .collect())
}

/// The signs one target got, as they count for one reader.
#[derive(Default, Serialize, Deserialize)]
struct Tally {
    mine: Vec<String>,
    counts: Vec<Count>,
    people: u64,
}

fn tally(viewer: u64, rows: &[&Reaction]) -> Tally {
    let mine: Vec<String> = rows
        .iter()
        .filter(|row| row.user_id == viewer)
        .map(|row| row.item_key.clone())
        .collect();
    let mut counts: Vec<Count> = builtin::KEYS
        .iter()
        .map(|key| Count {
            key: (*key).to_owned(),
            count: rows.iter().filter(|row| row.item_key == *key).count() as u64,
        })
        .filter(|held| held.count > 0)
        .collect();
    // Stable, so that equal numbers keep the order the signs are offered in.
    counts.sort_by_key(|held| std::cmp::Reverse(held.count));
    let people = rows.iter().map(|row| row.user_id).collect::<HashSet<_>>().len() as u64;

    Tally { mine, counts, people }
}

fn summary(tally: Tally, prefs: &Prefs, multiple: bool) -> Summary {
    let Tally { mine, counts, people } = tally;
    let hidden = if !prefs.show_counts {
        Some("choice")
    } else if prefs.hide_until_voted && mine.is_empty() {
        Some("vote")
    } else {
        None
    };
    let open = hidden.is_none();

    Summary {
        mine,
        marks: open.then(|| counts.iter().map(|held| held.count).sum()),
        counts: open.then_some(counts),
        people: open.then_some(people),
        hidden,
        multiple,
        quick: prefs.preferred.clone(),
        animate: prefs.animate,
        vibrate: prefs.vibrate,
    }
}

/// The reactions to several targets of one kind at once. `multiple` names those that take
/// several signs from one reader.
pub async fn summaries(
    viewer: u64,
    kind: &str,
    ids: &[u64],
    multiple: &HashSet<u64>,
) -> laravel::Result<HashMap<u64, Summary>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let prefs = prefs::of(viewer).await?;
    let mut tallies = tallies(viewer, kind, ids).await?;

    Ok(ids
        .iter()
        .map(|id| {
            let held = tallies.remove(id).unwrap_or_default();
            (*id, summary(held, &prefs, multiple.contains(id)))
        })
        .collect())
}

/// The numbers of a page of targets, kept until somebody reacts, blocks or changes their own
/// choices.
async fn tallies(viewer: u64, kind: &str, ids: &[u64]) -> laravel::Result<HashMap<u64, Tally>> {
    let named: Vec<String> = ids.iter().map(u64::to_string).collect();
    let what = format!("reactions:{kind}:{}", named.join(","));
    let sources = [Source::Own(viewer), Source::Graph, Source::Reactions];

    shared::remember(viewer, &what, &sources, shared::NUMBERS_MINUTES, || async move {
        let rows = counted(viewer, kind, ids).await?;
        let mut grouped: HashMap<u64, Vec<&Reaction>> = HashMap::new();
        for row in &rows {
            grouped.entry(row.target_id).or_default().push(row);
        }

        Ok(grouped
            .into_iter()
            .map(|(id, rows)| (id, tally(viewer, &rows)))
            .collect())
    })
    .await
}

pub async fn summary_of(viewer: u64, target: &Target, multiple: bool) -> laravel::Result<Summary> {
    let prefs = prefs::of(viewer).await?;
    let rows = counted(viewer, target.kind, &[target.id]).await?;
    let rows: Vec<&Reaction> = rows.iter().collect();

    Ok(summary(tally(viewer, &rows), &prefs, multiple))
}

/// Gives or takes back a sign. The wanted state is named, so sending it twice changes
/// nothing. `false` for a sign the target's set does not offer.
pub async fn apply(viewer: u64, target: &Target, key: &str, on: bool, multiple: bool) -> laravel::Result<bool> {
    if on && !builtin::KEYS.contains(&key) {
        return Ok(false);
    }
    let own = || {
        Reaction::query()
            .filter(Reaction::user_id.eq(viewer))
            .filter(Reaction::target_type.eq(target.kind))
            .filter(Reaction::target_id.eq(target.id))
    };
    if !on {
        own().filter(Reaction::item_key.eq(key)).delete().await?;
        shared::changed(Source::Reactions).await?;

        return Ok(true);
    }
    let slot = if multiple { key } else { SINGLE };
    db::transaction(async |_| {
        // One sign replaces whatever was there; several stand beside each other, among them
        // one given while only one was allowed.
        if !multiple {
            own().filter(col("reactions.slot").ne(SINGLE)).delete().await?;
        } else if let Some(mut alone) = own().filter(Reaction::slot.eq(SINGLE)).first().await? {
            let slot = alone.item_key.clone();
            if own().filter(Reaction::slot.eq(slot.as_str())).exists().await? {
                alone.delete().await?;
            } else {
                update!(alone { slot: slot }).await?;
            }
        }
        match own().filter(Reaction::slot.eq(slot)).first().await? {
            Some(mut held) => {
                update!(held {
                    set_id: builtin::SET,
                    item_key: key.to_owned(),
                })
                .await?;
            }
            None => {
                create!(Reaction {
                    user_id: viewer,
                    target_type: target.kind.to_owned(),
                    target_id: target.id,
                    set_id: builtin::SET,
                    item_key: key.to_owned(),
                    slot: slot.to_owned(),
                })
                .await?;
            }
        }

        Ok(())
    })
    .await?;
    shared::changed(Source::Reactions).await?;

    Ok(true)
}

/// Removes the reactions to targets that are going away.
pub async fn forget(kind: &str, ids: &[u64]) -> laravel::Result<()> {
    if !ids.is_empty() {
        Reaction::query()
            .filter(Reaction::target_type.eq(kind))
            .filter(Reaction::target_id.is_in(ids.to_vec()))
            .delete()
            .await?;
    }

    Ok(())
}

/// Removes the reactions to a post and to every reply under it.
pub async fn forget_post(post: u64) -> laravel::Result<()> {
    let replies: Vec<u64> = Comment::query()
        .filter(Comment::post_id.eq(post))
        .get()
        .await?
        .iter()
        .map(|row| row.id)
        .collect();
    forget(COMMENT, &replies).await?;
    forget(POST, &[post]).await
}

/// Whether the reactions under this post may be several from one reader.
pub async fn multiple(post: u64) -> laravel::Result<bool> {
    Ok(comments::controls::settings(post).await?.multiple)
}
