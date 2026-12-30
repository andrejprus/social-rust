//! Reactions to posts and replies. A target is found through the same rules that show it, and
//! every number and name is worked out for the one reader who asks: reactions of people kept
//! apart from them or gone from the portal are not there, and whoever chose not to see
//! numbers is sent none.

pub mod assets;
pub mod builtin;
pub mod offer;
pub mod people;
pub mod prefs;
pub mod sets;

use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db::{self, col};
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};

use crate::domain::accounts;
use crate::domain::comments::{self, blocked_with};
use crate::domain::notifications::{self, About, Event, Kind};
use crate::domain::shared::{self, Source};
use crate::models::{Comment, Post, Reaction, User};

pub use offer::Offer;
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
    pub post: Post,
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
                post: access.post,
            }))
        }
        COMMENT => {
            let Ok(id) = key.parse() else {
                return Ok(None);
            };

            Ok(comments::find(viewer, id).await?.map(|(access, comment)| Target {
                kind: COMMENT,
                id: comment.id,
                post: access.post,
            }))
        }
        _ => Ok(None),
    }
}

/// How a sign is named outside the database: a built-in one by its word, one of a made set
/// with the number of that set in front, so that equal words of two sets stay apart.
pub fn token(set: i64, key: &str) -> String {
    if set == builtin::SET {
        key.to_owned()
    } else {
        format!("{set}:{key}")
    }
}

/// The set and the word a token names.
pub fn parse(token: &str) -> (i64, &str) {
    token
        .split_once(':')
        .and_then(|(set, key)| Some((set.parse().ok()?, key)))
        .unwrap_or((builtin::SET, token))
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
    /// The signs of a made set, in the order offered. Nothing for the built-in ones.
    pub offer: Option<Vec<String>>,
    /// What the author of the post gave, told apart from the others. Nothing unless they
    /// let this reader know it.
    pub author: Vec<String>,
    /// The reader is that author: their own signs are not among the numbers.
    pub by_author: bool,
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
        .map(|row| token(row.set_id, &row.item_key))
        .collect();
    // Every stored sign is counted, also one that is no longer offered.
    let mut given: BTreeMap<(i64, usize, &str), u64> = BTreeMap::new();
    for row in rows {
        let place = builtin::KEYS
            .iter()
            .position(|key| *key == row.item_key)
            .unwrap_or(builtin::KEYS.len());
        *given.entry((row.set_id, place, row.item_key.as_str())).or_default() += 1;
    }
    let mut counts: Vec<Count> = given
        .into_iter()
        .map(|((set, _, key), count)| Count {
            key: token(set, key),
            count,
        })
        .collect();
    // Stable, so that equal numbers keep the order the signs are offered in.
    counts.sort_by_key(|held| std::cmp::Reverse(held.count));
    let people = rows.iter().map(|row| row.user_id).collect::<HashSet<_>>().len() as u64;

    Tally { mine, counts, people }
}

/// The post a set of targets belongs to, as their numbers depend on it.
struct Under {
    offer: Offer,
    multiple: bool,
}

async fn under(post: &Post, allowed: bool) -> laravel::Result<Under> {
    let offer = offer::of(post).await?;
    let multiple = allowed || offer.multiple;

    Ok(Under { offer, multiple })
}

/// Takes the author's signs out of the numbers of the others, to be shown on their own.
fn set_apart(tally: &mut Tally, author: &[String]) {
    if author.is_empty() {
        return;
    }
    for held in &mut tally.counts {
        if author.contains(&held.key) {
            held.count -= 1;
        }
    }
    tally.counts.retain(|held| held.count > 0);
    tally.people = tally.people.saturating_sub(1);
}

/// What the author of `post` gave to each target, where they let `viewer` know it. Asked
/// every time, never cached: who may see it can change at any moment.
async fn authors_signs(
    viewer: u64,
    post: &Post,
    kind: &str,
    ids: &[u64],
) -> laravel::Result<HashMap<u64, Vec<String>>> {
    let author = post.author_id;
    let given: Vec<Reaction> = Reaction::query()
        .filter(Reaction::user_id.eq(author))
        .filter(Reaction::target_type.eq(kind))
        .filter(Reaction::target_id.is_in(ids.to_vec()))
        .order_by(Reaction::id)
        .get()
        .await?
        .into_iter()
        .collect();
    if given.is_empty() || !prefs::named_to(viewer, &[author]).await?.contains(&author) {
        return Ok(HashMap::new());
    }
    // Only those that count for the reader at all.
    let counted: HashSet<u64> = counted(viewer, kind, ids)
        .await?
        .iter()
        .filter(|row| row.user_id == author)
        .map(|row| row.id)
        .collect();
    let mut found: HashMap<u64, Vec<String>> = HashMap::new();
    for row in given.iter().filter(|row| counted.contains(&row.id)) {
        found
            .entry(row.target_id)
            .or_default()
            .push(token(row.set_id, &row.item_key));
    }

    Ok(found)
}

fn summary(mut tally: Tally, prefs: &Prefs, under: &Under, viewer: u64, post: &Post, author: Vec<String>) -> Summary {
    let by_author = viewer == post.author_id;
    let voted = !tally.mine.is_empty();
    // Held back with the numbers until the reader has voted.
    let author = if prefs.show_counts && prefs.hide_until_voted && !voted {
        Vec::new()
    } else {
        author
    };
    set_apart(&mut tally, &author);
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
        multiple: under.multiple,
        quick: if under.offer.tokens.contains(&prefs.preferred) {
            prefs.preferred.clone()
        } else {
            under.offer.tokens.first().cloned().unwrap_or_default()
        },
        offer: (!under.offer.built_in).then(|| under.offer.tokens.clone()),
        author,
        by_author,
        animate: prefs.animate,
        vibrate: prefs.vibrate,
    }
}

/// The reactions to several targets of one kind under one post.
pub async fn summaries(viewer: u64, kind: &str, ids: &[u64], post: &Post) -> laravel::Result<HashMap<u64, Summary>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let prefs = prefs::of(viewer).await?;
    let under = under(post, multiple(post.id).await?).await?;
    let mut tallies = tallies(viewer, kind, ids).await?;
    let mut authored = authors_signs(viewer, post, kind, ids).await?;

    Ok(ids
        .iter()
        .map(|id| {
            let held = tallies.remove(id).unwrap_or_default();
            let author = authored.remove(id).unwrap_or_default();
            (*id, summary(held, &prefs, &under, viewer, post, author))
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

/// `multiple` is what the post's author allows; a set may allow it by itself.
pub async fn summary_of(viewer: u64, target: &Target, multiple: bool) -> laravel::Result<Summary> {
    let prefs = prefs::of(viewer).await?;
    let under = under(&target.post, multiple).await?;
    let rows = counted(viewer, target.kind, &[target.id]).await?;
    let rows: Vec<&Reaction> = rows.iter().collect();
    let author = authors_signs(viewer, &target.post, target.kind, &[target.id])
        .await?
        .remove(&target.id)
        .unwrap_or_default();

    Ok(summary(
        tally(viewer, &rows),
        &prefs,
        &under,
        viewer,
        &target.post,
        author,
    ))
}

/// Gives or takes back a sign. The wanted state is named, so sending it twice changes
/// nothing. `false` for a sign the target does not offer now; one can still take back a sign
/// that stopped being offered.
pub async fn apply(viewer: u64, target: &Target, sign: &str, on: bool, multiple: bool) -> laravel::Result<bool> {
    let Under { offer, multiple } = under(&target.post, multiple).await?;
    if on && !offer.tokens.iter().any(|offered| offered == sign) {
        return Ok(false);
    }
    let (set, key) = parse(sign);
    let own = || {
        Reaction::query()
            .filter(Reaction::user_id.eq(viewer))
            .filter(Reaction::target_type.eq(target.kind))
            .filter(Reaction::target_id.eq(target.id))
    };
    if !on {
        own()
            .filter(Reaction::set_id.eq(set))
            .filter(Reaction::item_key.eq(key))
            .delete()
            .await?;
        shared::changed(Source::Reactions).await?;

        return Ok(true);
    }
    let slot = if multiple { sign } else { SINGLE };
    db::transaction(async |_| {
        // One sign replaces whatever was there; several stand beside each other, among them
        // one given while only one was allowed.
        if !multiple {
            own().filter(col("reactions.slot").ne(SINGLE)).delete().await?;
        } else if let Some(mut alone) = own().filter(Reaction::slot.eq(SINGLE)).first().await? {
            let slot = token(alone.set_id, &alone.item_key);
            if own().filter(Reaction::slot.eq(slot.as_str())).exists().await? {
                alone.delete().await?;
            } else {
                update!(alone { slot: slot }).await?;
            }
        }
        match own().filter(Reaction::slot.eq(slot)).first().await? {
            Some(mut held) => {
                update!(held {
                    set_id: set,
                    item_key: key.to_owned(),
                })
                .await?;
            }
            None => {
                create!(Reaction {
                    user_id: viewer,
                    target_type: target.kind.to_owned(),
                    target_id: target.id,
                    set_id: set,
                    item_key: key.to_owned(),
                    slot: slot.to_owned(),
                })
                .await?;
            }
        }
        announce(viewer, target).await?;

        Ok(())
    })
    .await?;
    shared::changed(Source::Reactions).await?;

    Ok(true)
}

/// Tells the writer of the post or reply, once for each person who reacts to it. Who it was is
/// said only where that person lets the writer know.
async fn announce(viewer: u64, target: &Target) -> laravel::Result<()> {
    let (owner, about) = if target.kind == POST {
        (Some(target.post.author_id), About::Post(target.post.id))
    } else {
        let author = Comment::find(target.id).await?.and_then(|row| row.author_id);
        (author, About::Comment(target.id))
    };
    let Some(owner) = owner else {
        return Ok(());
    };
    let key = format!("reaction:{}:{}:{viewer}", target.kind, target.id);
    let mut event = Event::new(owner, Kind::Reaction, key, about)
        .by(viewer)
        .on_post(target.post.id);
    event.named = prefs::named_to(owner, &[viewer]).await?.contains(&viewer);
    notifications::record(event).await?;

    Ok(())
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

/// Whether the author of the post lets one reader give several signs under it.
pub async fn multiple(post: u64) -> laravel::Result<bool> {
    Ok(comments::controls::settings(post).await?.multiple)
}
