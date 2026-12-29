//! Starter sets: authors a member recommends together. Any member may look at one, leave
//! some of its authors out and follow the rest; everybody sees only the authors whose
//! profile is open to them.

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use serde::Serialize;

use crate::domain::follows::{self, Followed};
use crate::domain::friends::{self, PersonSummary};
use crate::models::{StarterSet, StarterSetAuthor, User};

pub const MAX_SETS: u64 = 20;
pub const MAX_AUTHORS: usize = 50;
const PER_PAGE: u64 = 20;

/// Accounts `viewer` comes across whose card is open to them, and `viewer` themselves.
fn open_to(column: &str, viewer: u64) -> Condition {
    col(column).eq(viewer) | (follows::around(column, viewer) & friends::shown_to(column, viewer))
}

fn members_of(set: u64) -> db::Builder {
    db::table("starter_set_authors")
        .select(["author_id"])
        .filter(col("starter_set_authors.starter_set_id").eq(set))
}

/// The set, unless its curator is hidden from the viewer.
pub async fn find(viewer: u64, id: u64) -> laravel::Result<Option<StarterSet>> {
    StarterSet::query()
        .filter(StarterSet::id.eq(id))
        .filter(open_to("starter_sets.curator_id", viewer))
        .first()
        .await
}

async fn people(viewer: u64, wanted: Condition) -> laravel::Result<Vec<PersonSummary>> {
    let users = User::query()
        .filter(wanted)
        .order_by(User::name)
        .order_by(User::id)
        .limit(500)
        .get()
        .await?;
    let ids: Vec<u64> = users.iter().map(|user| user.id).collect();

    friends::summaries(viewer, &ids).await
}

/// The authors of a set as the viewer may see them.
pub async fn authors(viewer: u64, set: u64) -> laravel::Result<Vec<PersonSummary>> {
    people(
        viewer,
        col("users.id").is_in(members_of(set)) & open_to("users.id", viewer),
    )
    .await
}

/// Whom a curator can put in a set: those they follow and their friends.
pub async fn candidates(curator: u64) -> laravel::Result<Vec<PersonSummary>> {
    let followed = db::table("follows")
        .select(["followed_id"])
        .filter(col("follows.follower_id").eq(curator) & col("follows.status").eq("active"));

    people(
        curator,
        (col("users.id").is_in(followed) | friends::ids_condition("users.id", curator))
            & follows::around("users.id", curator)
            & friends::shown_to("users.id", curator),
    )
    .await
}

#[derive(Debug, Serialize)]
pub struct Card {
    pub id: u64,
    pub name: String,
    pub description: String,
    /// Absent for one's own sets.
    pub curator: Option<PersonSummary>,
    /// The authors the reader can see in it.
    pub authors: u64,
}

async fn card(viewer: u64, set: &StarterSet) -> laravel::Result<Card> {
    let authors = User::query()
        .filter(col("users.id").is_in(members_of(set.id)) & open_to("users.id", viewer))
        .count()
        .await?;
    let curator = if set.curator_id == viewer {
        None
    } else {
        friends::summary(viewer, set.curator_id).await?
    };

    Ok(Card {
        id: set.id,
        name: set.name.clone(),
        description: set.description.clone(),
        curator,
        authors,
    })
}

pub async fn own(viewer: u64) -> laravel::Result<Vec<Card>> {
    let sets = StarterSet::query()
        .filter(StarterSet::curator_id.eq(viewer))
        .order_by(StarterSet::name)
        .get()
        .await?;
    let mut cards = Vec::new();
    for set in sets.iter() {
        cards.push(card(viewer, set).await?);
    }

    Ok(cards)
}

/// Other members' sets, newest first.
pub async fn others(viewer: u64) -> laravel::Result<friends::Page<Card>> {
    let rows: Paginator<StarterSet> = StarterSet::query()
        .filter(StarterSet::curator_id.ne(viewer))
        .filter(open_to("starter_sets.curator_id", viewer))
        .order_by(StarterSet::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let mut items = Vec::new();
    for set in rows.into_items() {
        items.push(card(viewer, &set).await?);
    }

    Ok(friends::Page {
        items,
        total,
        previous,
        next,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done(u64),
    NotFound,
    NameTaken,
    TooMany,
}

/// Creates a set, or changes one of the curator's own. Only candidates and authors already in
/// it can be kept.
pub async fn save(
    curator: u64,
    id: Option<u64>,
    name: &str,
    description: &str,
    wanted: &[u64],
) -> laravel::Result<Outcome> {
    let (name, description) = (name.trim().to_owned(), description.trim().to_owned());
    let saved = db::transaction(async |_| {
        let existing = match id {
            Some(id) => {
                let found = StarterSet::query()
                    .filter(StarterSet::id.eq(id) & StarterSet::curator_id.eq(curator))
                    .first()
                    .await?;
                if found.is_none() {
                    return Ok(Outcome::NotFound);
                }
                found
            }
            None => {
                if StarterSet::query()
                    .filter(StarterSet::curator_id.eq(curator))
                    .count()
                    .await?
                    >= MAX_SETS
                {
                    return Ok(Outcome::TooMany);
                }
                None
            }
        };
        let mut allowed: Vec<u64> = candidates(curator).await?.iter().map(|person| person.id).collect();
        let held = match &existing {
            Some(set) => StarterSetAuthor::query()
                .filter(StarterSetAuthor::starter_set_id.eq(set.id))
                .get()
                .await?
                .into_iter()
                .collect(),
            None => Vec::new(),
        };
        allowed.extend(held.iter().map(|row: &StarterSetAuthor| row.author_id));
        // The form lists only the authors the curator can see now. One who is out of sight
        // for the time being was not left out: they stay, and keep their place in the set.
        let seen: Vec<u64> = match &existing {
            Some(set) => authors(curator, set.id).await?.iter().map(|person| person.id).collect(),
            None => Vec::new(),
        };
        let hidden: Vec<u64> = held
            .iter()
            .map(|row: &StarterSetAuthor| row.author_id)
            .filter(|author| !seen.contains(author))
            .collect();
        let mut chosen: Vec<u64> = wanted
            .iter()
            .copied()
            .filter(|id| allowed.contains(id) && !hidden.contains(id))
            .collect();
        chosen.sort_unstable();
        chosen.dedup();
        chosen.truncate(MAX_AUTHORS.saturating_sub(hidden.len()));

        let set = match existing {
            Some(mut set) => {
                update!(set {
                    name: name.as_str(),
                    description: description.as_str(),
                })
                .await?;
                set
            }
            None => {
                create!(StarterSet {
                    curator_id: curator,
                    name: name.as_str(),
                    description: description.as_str(),
                })
                .await?
            }
        };
        let mut kept = Vec::new();
        for row in held {
            if chosen.contains(&row.author_id) || hidden.contains(&row.author_id) {
                kept.push(row.author_id);
            } else {
                row.delete().await?;
            }
        }
        for author in chosen.into_iter().filter(|author| !kept.contains(author)) {
            create!(StarterSetAuthor {
                starter_set_id: set.id,
                author_id: author,
            })
            .await?;
        }

        Ok(Outcome::Done(set.id))
    })
    .await;

    match saved {
        Err(error) if db::is_unique_violation(&error) => Ok(Outcome::NameTaken),
        other => other,
    }
}

/// A block takes each of the two out of the other's sets, so that neither goes on being
/// recommended by somebody they blocked or were blocked by.
pub(crate) async fn sever(one: u64, other: u64) -> laravel::Result<()> {
    for (curator, author) in [(one, other), (other, one)] {
        let sets = db::table("starter_sets")
            .select(["id"])
            .filter(col("starter_sets.curator_id").eq(curator));
        let rows = StarterSetAuthor::query()
            .filter(StarterSetAuthor::author_id.eq(author))
            .filter(col("starter_set_authors.starter_set_id").is_in(sets))
            .get()
            .await?;
        for row in rows.into_iter() {
            row.delete().await?;
        }
    }

    Ok(())
}

/// Deletes one of the curator's sets. Those who followed from it keep following.
pub async fn delete(curator: u64, id: u64) -> laravel::Result<bool> {
    let Some(set) = StarterSet::query()
        .filter(StarterSet::id.eq(id) & StarterSet::curator_id.eq(curator))
        .first()
        .await?
    else {
        return Ok(false);
    };
    set.delete().await?;

    Ok(true)
}

/// Follows every author of the set the viewer sees and did not leave out, and says how it went
/// for each; `None` when the set is not there for them.
pub async fn follow(viewer: u64, id: u64, left_out: &[u64]) -> laravel::Result<Option<Vec<(u64, Followed)>>> {
    if find(viewer, id).await?.is_none() {
        return Ok(None);
    }
    let mut results = Vec::new();
    for author in authors(viewer, id).await?.into_iter().take(MAX_AUTHORS) {
        if author.id == viewer || left_out.contains(&author.id) {
            continue;
        }
        results.push((author.id, follows::follow_via(viewer, author.id, "starter_set").await?));
    }

    Ok(Some(results))
}
