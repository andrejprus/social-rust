//! Feeds the reader puts together. A set draws from authors, public topics and other sets of
//! the same reader, and may keep only the posts that meet its conditions. It is read with the
//! reader's rights of the moment: a set never shows what its sources would not show anyway.

use std::collections::{BTreeMap, HashMap};

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::covers;
use super::scope::{Scope, marked, of_topics};
use super::{Tab, rules, window};
use crate::domain::friends::{self, PersonSummary};
use crate::domain::posts::{LANGUAGES, list, mentions};
use crate::domain::shared::{self, Source};
use crate::domain::{follows, onboarding, starter_sets};
use crate::models::{FeedSet, FeedSetCriterion, FeedSetSource, Post, User};

pub const MAX_SETS: u64 = 20;
pub const MAX_SOURCES: u64 = 30;
pub const MAX_CRITERIA: u64 = 30;
pub const MAX_GROUPS: i64 = 5;
/// A set in a set in a set goes no further than this.
pub const MAX_DEPTH: usize = 5;
pub const NAME_MAX: usize = 60;
pub const DESCRIPTION_MAX: usize = 300;
pub const COVERS: [&str; 8] = [
    "general",
    "nature",
    "technology",
    "food",
    "sport",
    "travel",
    "art",
    "music",
];
pub const WINDOWS: [i64; 5] = [0, 1, 7, 30, 90];
pub const FIELDS: [&str; 5] = ["topic", "author", "language", "format", "link"];
pub const KINDS: [&str; 3] = ["author", "topic", "set"];
const FORMATS: [&str; 4] = ["text", "image", "mixed", "poll"];
/// How far back two sets are compared, and through how many posts of each at most.
pub const COMPARED_DAYS: i64 = 30;
const COMPARED: u64 = 1000;
/// The posts only one of two sets has that are listed.
const LISTED: usize = 10;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// A set as the feed reads it, with the sets inside it.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    pub id: u64,
    pub authors: Vec<u64>,
    pub topics: Vec<String>,
    pub nested: Vec<Resolved>,
    /// Groups of conditions, any of which a post may meet.
    groups: Vec<Vec<(String, String)>>,
    match_all: bool,
    window_days: i64,
    /// The sources written down, whether or not they still give anything.
    listed: usize,
}

fn by(authors: &[u64]) -> Condition {
    col("posts.author_id").is_in(authors.to_vec())
}

/// One condition of a set.
pub fn criterion(field: &str, value: &str) -> Condition {
    let nothing = || by(&[]);
    match field {
        "topic" => marked(vec![value.to_owned()]),
        "author" => value
            .parse::<u64>()
            .map_or_else(|_| nothing(), |id| col("posts.author_id").eq(id)),
        "language" => col("posts.language").eq(value.to_owned()),
        "format" => col("posts.format").eq(value.to_owned()),
        "link" if value == "yes" => col("posts.canonical_url").is_not_null(),
        "link" => col("posts.canonical_url").is_null(),
        _ => nothing(),
    }
}

impl Resolved {
    pub fn has_sources(&self) -> bool {
        self.listed > 0
    }

    /// The posts the sources of this set and of those in it give.
    pub fn sources(&self) -> Condition {
        let mut found = by(&self.authors) | of_topics(self.topics.clone());
        for nested in &self.nested {
            found |= nested.sources();
        }

        found
    }

    /// Every author named here or further in.
    fn all_authors(&self) -> Vec<u64> {
        let mut found = self.authors.clone();
        found.extend(self.nested.iter().flat_map(Resolved::all_authors));

        found
    }

    /// The conditions: of one group all hold, though of two values of one kind either will
    /// do, but for topics where all of them are asked for.
    fn met(&self) -> Condition {
        let mut any: Option<Condition> = None;
        for group in &self.groups {
            let mut all = col("posts.id").is_not_null();
            for field in FIELDS {
                let mut values = group.iter().filter(|(of, _)| of == field);
                let Some((_, first)) = values.next() else {
                    continue;
                };
                let every = self.match_all && field == "topic";
                let mut held = criterion(field, first);
                for (_, value) in values {
                    match every {
                        true => held &= criterion(field, value),
                        false => held |= criterion(field, value),
                    }
                }
                all &= held;
            }
            any = Some(match any {
                Some(before) => before | all,
                None => all,
            });
        }

        any.unwrap_or_else(|| col("posts.id").is_not_null())
    }

    fn matching(&self, slice: Timestamp, windowed: bool) -> Condition {
        let mut found = by(&self.authors) | of_topics(self.topics.clone());
        for nested in &self.nested {
            found |= nested.matching(slice, windowed);
        }
        found &= self.met();
        // Counted back from the moment the reading began, so that pages do not lose posts.
        if windowed && self.window_days > 0 {
            found &= col("posts.published_at").ge(slice - (self.window_days * 24).hours());
        }

        found
    }

    /// What the set holds as of `slice`.
    pub fn condition(&self, slice: Timestamp) -> Condition {
        self.matching(slice, true)
    }
}

/// All of one reader's sets with what they are made of.
#[derive(Debug, Default)]
pub struct Library {
    pub sets: Vec<FeedSet>,
    pub sources: Vec<FeedSetSource>,
    pub criteria: Vec<FeedSetCriterion>,
}

impl Library {
    pub async fn of(owner: u64) -> laravel::Result<Self> {
        let sets: Vec<FeedSet> = FeedSet::query()
            .filter(FeedSet::user_id.eq(owner))
            .order_by(FeedSet::position)
            .order_by(FeedSet::id)
            .get()
            .await?
            .into_iter()
            .collect();
        let ids: Vec<u64> = sets.iter().map(|set| set.id).collect();
        let sources = FeedSetSource::query()
            .filter(FeedSetSource::feed_set_id.is_in(ids.clone()))
            .order_by(FeedSetSource::id)
            .get()
            .await?
            .into_iter()
            .collect();
        let criteria = FeedSetCriterion::query()
            .filter(FeedSetCriterion::feed_set_id.is_in(ids))
            .order_by(FeedSetCriterion::group_no)
            .order_by(FeedSetCriterion::id)
            .get()
            .await?
            .into_iter()
            .collect();

        Ok(Self {
            sets,
            sources,
            criteria,
        })
    }

    pub fn set(&self, id: u64) -> Option<&FeedSet> {
        self.sets.iter().find(|set| set.id == id)
    }

    fn sources_of(&self, id: u64) -> impl Iterator<Item = &FeedSetSource> {
        self.sources
            .iter()
            .filter(move |source| source.feed_set_id == id && !source.dropped)
    }

    fn criteria_of(&self, id: u64) -> impl Iterator<Item = &FeedSetCriterion> {
        self.criteria
            .iter()
            .filter(move |row| row.feed_set_id == id && !row.dropped)
    }

    /// The set as it is read. A set inside itself, or too deep, adds nothing.
    pub fn resolve(&self, id: u64) -> Option<Resolved> {
        self.walk(id, &mut Vec::new())
    }

    fn walk(&self, id: u64, path: &mut Vec<u64>) -> Option<Resolved> {
        if path.contains(&id) || path.len() >= MAX_DEPTH {
            return None;
        }
        let set = self.set(id)?;
        let offered = onboarding::offered_interests();
        let mut found = Resolved {
            id,
            match_all: set.match_all,
            window_days: set.window_days,
            ..Resolved::default()
        };
        path.push(id);
        for source in self.sources_of(id) {
            found.listed += 1;
            match source.kind.as_str() {
                "author" => found.authors.extend(source.key.parse::<u64>().ok()),
                "topic" if offered.contains(&source.key) => found.topics.push(source.key.clone()),
                "set" => found
                    .nested
                    .extend(source.key.parse().ok().and_then(|child| self.walk(child, path))),
                _ => {}
            }
        }
        path.pop();
        let mut groups: BTreeMap<i64, Vec<(String, String)>> = BTreeMap::new();
        for row in self.criteria_of(id) {
            groups
                .entry(row.group_no)
                .or_default()
                .push((row.field.clone(), row.value.clone()));
        }
        found.groups = groups.into_values().collect();

        Some(found)
    }

    /// The sets inside `id`, with one more edge that may not be saved yet.
    fn inside(&self, id: u64, extra: Option<(u64, u64)>) -> Vec<u64> {
        let mut found: Vec<u64> = self
            .sources_of(id)
            .filter(|source| source.kind == "set")
            .filter_map(|source| source.key.parse().ok())
            .collect();
        if let Some((from, to)) = extra
            && from == id
        {
            found.push(to);
        }

        found
    }

    /// How many sets stand one in another from `id` down; nothing where one holds itself.
    fn height(&self, id: u64, extra: Option<(u64, u64)>, path: &mut Vec<u64>) -> Option<usize> {
        if path.contains(&id) {
            return None;
        }
        path.push(id);
        let mut tallest = 0;
        for child in self.inside(id, extra) {
            tallest = tallest.max(self.height(child, extra, path)?);
        }
        path.pop();

        Some(tallest + 1)
    }

    /// Whether `child` may be put into `parent`: no set ends up inside itself or too deep.
    pub fn may_hold(&self, parent: u64, child: u64) -> bool {
        parent != child
            && self.sets.iter().all(|set| {
                self.height(set.id, Some((parent, child)), &mut Vec::new())
                    .is_some_and(|height| height <= MAX_DEPTH)
            })
    }
}

/// Why something was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Name,
    Description,
    Cover,
    Window,
    TooMany,
    Source,
    Cycle,
    Criterion,
    Group,
    Hotkey,
    Until,
}

/// What a form says of a set.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub name: String,
    pub description: String,
    pub cover: String,
    pub match_all: bool,
    pub window_days: i64,
    pub follow_updates: bool,
    pub inherit_criteria: bool,
}

fn checked(draft: &mut Draft) -> Result<(), Refused> {
    draft.name = draft.name.split_whitespace().collect::<Vec<_>>().join(" ");
    draft.description = draft.description.trim().to_owned();
    if draft.name.is_empty() || draft.name.chars().count() > NAME_MAX {
        return Err(Refused::Name);
    }
    if draft.description.chars().count() > DESCRIPTION_MAX {
        return Err(Refused::Description);
    }
    if !COVERS.contains(&draft.cover.as_str()) {
        return Err(Refused::Cover);
    }
    if !WINDOWS.contains(&draft.window_days) {
        return Err(Refused::Window);
    }

    Ok(())
}

/// The reader's own set; another's number is the same as none.
pub async fn own(owner: u64, id: u64) -> laravel::Result<Option<FeedSet>> {
    FeedSet::first_where(FeedSet::id.eq(id) & FeedSet::user_id.eq(owner)).await
}

async fn count_of(owner: u64) -> laravel::Result<u64> {
    FeedSet::query().filter(FeedSet::user_id.eq(owner)).count().await
}

async fn next_position(owner: u64) -> laravel::Result<i64> {
    Ok(FeedSet::query()
        .filter(FeedSet::user_id.eq(owner))
        .order_by(FeedSet::position.desc())
        .first()
        .await?
        .map_or(1, |set| set.position + 1))
}

/// A new set. The same name sent twice is one set.
pub async fn create(owner: u64, mut draft: Draft) -> laravel::Result<Result<u64, Refused>> {
    shared::then_changed(Source::Own(owner), async {
        if let Err(refused) = checked(&mut draft) {
            return Ok(Err(refused));
        }
        db::transaction(async |_| {
            let same =
                FeedSet::first_where(FeedSet::user_id.eq(owner) & col("feed_sets.name").eq(draft.name.clone())).await?;
            if let Some(same) = same {
                return Ok(Ok(same.id));
            }
            if count_of(owner).await? >= MAX_SETS {
                return Ok(Err(Refused::TooMany));
            }
            let set = create!(FeedSet {
                user_id: owner,
                name: draft.name.clone(),
                description: draft.description.clone(),
                cover: draft.cover.clone(),
                match_all: draft.match_all,
                window_days: draft.window_days,
                follow_updates: false,
                inherit_criteria: true,
                origin_revision: 0_i64,
                position: next_position(owner).await?,
            })
            .await?;

            Ok(Ok(set.id))
        })
        .await
    })
    .await
}

/// `None` where the reader has no such set.
pub async fn change(owner: u64, id: u64, mut draft: Draft) -> laravel::Result<Option<Result<(), Refused>>> {
    shared::then_changed(Source::Own(owner), async {
        if own(owner, id).await?.is_none() {
            return Ok(None);
        }
        if let Err(refused) = checked(&mut draft) {
            return Ok(Some(Err(refused)));
        }
        db::transaction(async |_| {
            let Some(mut set) = own(owner, id).await? else {
                return Ok(None);
            };
            // Those who copied it are offered the change where it is one of what is chosen.
            let chosen = set.match_all != draft.match_all || set.window_days != draft.window_days;
            let revision = set.revision + i64::from(chosen);
            update!(set {
                name: draft.name.clone(),
                description: draft.description.clone(),
                cover: draft.cover.clone(),
                match_all: draft.match_all,
                window_days: draft.window_days,
                follow_updates: draft.follow_updates,
                inherit_criteria: draft.inherit_criteria,
                revision: revision,
            })
            .await?;

            Ok(Some(Ok(())))
        })
        .await
    })
    .await
}

/// How a set is reached.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    pub hotkey: Option<i64>,
    pub on_home: bool,
    pub starts_home: bool,
    /// `YYYY-MM-DD`, or empty to show it now.
    pub hidden_until: String,
}

pub async fn reach(owner: u64, id: u64, reach: Reach) -> laravel::Result<Option<Result<(), Refused>>> {
    shared::then_changed(Source::Own(owner), async {
        let Some(held) = own(owner, id).await? else {
            return Ok(None);
        };
        if reach.hotkey.is_some_and(|key| !(1..=9).contains(&key)) {
            return Ok(Some(Err(Refused::Hotkey)));
        }
        let until = match reach.hidden_until.trim() {
            "" => None,
            // A day already set stays, past or not; a new one lies ahead.
            text => match text.parse::<Date>() {
                Ok(until) if held.hidden_until == Some(until) || until > rules::today(owner).await? => Some(until),
                _ => return Ok(Some(Err(Refused::Until))),
            },
        };
        db::transaction(async |_| {
            let Some(mut set) = own(owner, id).await? else {
                return Ok(None);
            };
            if let Some(key) = reach.hotkey
                && FeedSet::query()
                    .filter(FeedSet::user_id.eq(owner) & FeedSet::id.ne(id) & col("feed_sets.hotkey").eq(key))
                    .exists()
                    .await?
            {
                return Ok(Some(Err(Refused::Hotkey)));
            }
            if reach.starts_home {
                let others = FeedSet::query()
                    .filter(FeedSet::user_id.eq(owner) & FeedSet::id.ne(id) & col("feed_sets.starts_home").eq(true))
                    .get()
                    .await?;
                for mut other in others {
                    update!(other { starts_home: false }).await?;
                }
            }
            update!(set {
                hotkey: reach.hotkey,
                on_home: reach.on_home || reach.starts_home,
                starts_home: reach.starts_home,
                hidden_until: until,
            })
            .await?;

            Ok(Some(Ok(())))
        })
        .await
    })
    .await
}

/// Puts the sets in this order. `false`, and nothing changed, unless these are the reader's
/// sets, each once.
pub async fn reorder(owner: u64, ids: &[u64]) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(owner), async {
        db::transaction(async |_| {
            let sets = Library::of(owner).await?.sets;
            if ids.len() != sets.len() || !sets.iter().all(|set| ids.contains(&set.id)) {
                return Ok(false);
            }
            for mut set in sets {
                let at = ids.iter().position(|id| *id == set.id).map_or(0, |at| at as i64 + 1);
                if set.position != at {
                    update!(set { position: at }).await?;
                }
            }

            Ok(true)
        })
        .await
    })
    .await
}

async fn bump(set: u64) -> laravel::Result<()> {
    if let Some(mut set) = FeedSet::find(set).await? {
        let revision = set.revision + 1;
        update!(set { revision: revision }).await?;
    }

    Ok(())
}

/// Takes a set away, out of every set that held it too.
pub async fn remove(owner: u64, id: u64) -> laravel::Result<bool> {
    let picture = own(owner, id).await?.and_then(|set| set.cover_path);
    let removed = shared::then_changed(Source::Own(owner), async {
        db::transaction(async |_| {
            let library = Library::of(owner).await?;
            let Some(set) = library.set(id).cloned() else {
                return Ok(false);
            };
            let holding = library
                .sources
                .iter()
                .filter(|source| source.kind == "set" && source.key == id.to_string());
            for source in holding.cloned() {
                let parent = source.feed_set_id;
                source.delete().await?;
                bump(parent).await?;
            }
            set.delete().await?;

            Ok(true)
        })
        .await
    })
    .await?;
    if removed {
        covers::forget(picture).await?;
    }

    Ok(removed)
}

/// Writes a copy of the composition. `inherited` marks it as coming from elsewhere.
async fn put(
    set: u64,
    sources: &[(String, String, bool)],
    criteria: &[(i64, String, String)],
    inherited: bool,
) -> laravel::Result<()> {
    for (kind, key, private) in sources {
        create!(FeedSetSource {
            feed_set_id: set,
            kind: kind.clone(),
            key: key.clone(),
            private: *private,
            inherited: inherited,
        })
        .await?;
    }
    for (group_no, field, value) in criteria {
        create!(FeedSetCriterion {
            feed_set_id: set,
            group_no: *group_no,
            field: field.clone(),
            value: value.clone(),
            inherited: inherited,
        })
        .await?;
    }

    Ok(())
}

/// A personal branch of one's own set, to change without touching it.
pub async fn fork(owner: u64, id: u64, name: String) -> laravel::Result<Option<Result<u64, Refused>>> {
    shared::then_changed(Source::Own(owner), async {
        db::transaction(async |_| {
            let library = Library::of(owner).await?;
            let Some(set) = library.set(id) else {
                return Ok(None);
            };
            let name: String = name.chars().take(NAME_MAX).collect();
            let same = library
                .sets
                .iter()
                .find(|one| one.forked_from_id == Some(id) && one.name == name);
            if let Some(same) = same {
                return Ok(Some(Ok(same.id)));
            }
            if library.sets.len() as u64 >= MAX_SETS {
                return Ok(Some(Err(Refused::TooMany)));
            }
            let copy = create!(FeedSet {
                user_id: owner,
                name: name.clone(),
                description: set.description.clone(),
                cover: set.cover.clone(),
                cover_path: set.cover_path.clone(),
                cover_alt: set.cover_alt.clone(),
                match_all: set.match_all,
                window_days: set.window_days,
                forked_from_id: Some(id),
                follow_updates: false,
                inherit_criteria: true,
                origin_revision: set.revision,
                position: next_position(owner).await?,
            })
            .await?;
            let sources: Vec<_> = library
                .sources_of(id)
                .map(|row| (row.kind.clone(), row.key.clone(), row.private))
                .collect();
            let criteria: Vec<_> = library
                .criteria_of(id)
                .map(|row| (row.group_no, row.field.clone(), row.value.clone()))
                .collect();
            put(copy.id, &sources, &criteria, false).await?;

            Ok(Some(Ok(copy.id)))
        })
        .await
    })
    .await
}

/// Of `ids`, the accounts whose card `viewer` may see, and the viewer themselves.
pub async fn visible(viewer: u64, ids: &[u64]) -> laravel::Result<Vec<PersonSummary>> {
    let users = User::query()
        .filter(
            col("users.id").is_in(ids.to_vec())
                & (col("users.id").eq(viewer)
                    | (follows::around("users.id", viewer) & friends::shown_to("users.id", viewer))),
        )
        .order_by(User::name)
        .get()
        .await?;

    friends::summaries(viewer, &users.iter().map(|user| user.id).collect::<Vec<_>>()).await
}

/// The authors a set can be given: those followed and friends.
pub async fn candidates(owner: u64) -> laravel::Result<Vec<PersonSummary>> {
    starter_sets::candidates(owner).await
}

/// Adds a source, or brings back one that came with a copy and was taken off.
pub async fn add_source(
    owner: u64,
    id: u64,
    kind: &str,
    key: &str,
    private: bool,
) -> laravel::Result<Option<Result<(), Refused>>> {
    shared::then_changed(Source::Own(owner), async {
        if own(owner, id).await?.is_none() {
            return Ok(None);
        }
        let known = match (kind, key.parse::<u64>()) {
            ("author", Ok(author)) => candidates(owner).await?.iter().any(|person| person.id == author),
            ("topic", _) => onboarding::offered_interests().iter().any(|topic| topic == key),
            ("set", Ok(child)) => own(owner, child).await?.is_some(),
            _ => false,
        };
        if !known {
            return Ok(Some(Err(Refused::Source)));
        }
        db::transaction(async |_| {
            let library = Library::of(owner).await?;
            if kind == "set"
                && let Ok(child) = key.parse()
                && !library.may_hold(id, child)
            {
                return Ok(Some(Err(Refused::Cycle)));
            }
            let held = library
                .sources
                .iter()
                .find(|source| source.feed_set_id == id && source.kind == kind && source.key == key);
            match held {
                Some(source) if !source.dropped => return Ok(Some(Ok(()))),
                Some(source) => {
                    let mut source = source.clone();
                    update!(source {
                        dropped: false,
                        private: private,
                    })
                    .await?;
                }
                None => {
                    if library.sources_of(id).count() as u64 >= MAX_SOURCES {
                        return Ok(Some(Err(Refused::TooMany)));
                    }
                    put(id, &[(kind.to_owned(), key.to_owned(), private)], &[], false).await?;
                }
            }
            bump(id).await?;

            Ok(Some(Ok(())))
        })
        .await
    })
    .await
}

async fn own_source(owner: u64, id: u64, source: u64) -> laravel::Result<Option<FeedSetSource>> {
    if own(owner, id).await?.is_none() {
        return Ok(None);
    }

    FeedSetSource::first_where(FeedSetSource::id.eq(source) & FeedSetSource::feed_set_id.eq(id)).await
}

/// Keeps a source out of what is shared, or puts it back.
pub async fn keep_private(owner: u64, id: u64, source: u64, private: bool) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(owner), async {
        let Some(mut source) = own_source(owner, id, source).await? else {
            return Ok(false);
        };
        if source.private != private {
            update!(source { private: private }).await?;
            bump(id).await?;
        }

        Ok(true)
    })
    .await
}

pub async fn remove_source(owner: u64, id: u64, source: u64) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(owner), async {
        let Some(mut source) = own_source(owner, id, source).await? else {
            return Ok(false);
        };
        // One that came with a copy is remembered as taken off, or an update would bring it back.
        if source.inherited {
            update!(source { dropped: true }).await?;
        } else {
            source.delete().await?;
        }
        bump(id).await?;

        Ok(true)
    })
    .await
}

fn known_value(field: &str, value: &str) -> bool {
    match field {
        "topic" => onboarding::offered_interests().iter().any(|topic| topic == value),
        "language" => LANGUAGES.contains(&value),
        "format" => FORMATS.contains(&value),
        "link" => value == "yes" || value == "no",
        _ => false,
    }
}

pub async fn add_criterion(
    owner: u64,
    id: u64,
    group_no: i64,
    field: &str,
    value: &str,
) -> laravel::Result<Option<Result<(), Refused>>> {
    shared::then_changed(Source::Own(owner), async {
        if own(owner, id).await?.is_none() {
            return Ok(None);
        }
        if !(1..=MAX_GROUPS).contains(&group_no) {
            return Ok(Some(Err(Refused::Group)));
        }
        let known = match field {
            "author" => match value.parse::<u64>() {
                Ok(author) => candidates(owner).await?.iter().any(|person| person.id == author),
                Err(_) => false,
            },
            _ => known_value(field, value),
        };
        if !known {
            return Ok(Some(Err(Refused::Criterion)));
        }
        db::transaction(async |_| {
            let library = Library::of(owner).await?;
            let held = library.criteria.iter().find(|row| {
                row.feed_set_id == id && row.group_no == group_no && row.field == field && row.value == value
            });
            match held {
                Some(row) if !row.dropped => return Ok(Some(Ok(()))),
                Some(row) => {
                    let mut row = row.clone();
                    update!(row { dropped: false }).await?;
                }
                None => {
                    if library.criteria_of(id).count() as u64 >= MAX_CRITERIA {
                        return Ok(Some(Err(Refused::TooMany)));
                    }
                    put(id, &[], &[(group_no, field.to_owned(), value.to_owned())], false).await?;
                }
            }
            bump(id).await?;

            Ok(Some(Ok(())))
        })
        .await
    })
    .await
}

pub async fn remove_criterion(owner: u64, id: u64, criterion: u64) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(owner), async {
        if own(owner, id).await?.is_none() {
            return Ok(false);
        }
        let wanted = FeedSetCriterion::id.eq(criterion) & FeedSetCriterion::feed_set_id.eq(id);
        let Some(mut row) = FeedSetCriterion::first_where(wanted).await? else {
            return Ok(false);
        };
        if row.inherited {
            update!(row { dropped: true }).await?;
        } else {
            row.delete().await?;
        }
        bump(id).await?;

        Ok(true)
    })
    .await
}

/// A source or a condition with what it is called, where it has a name the reader may see.
#[derive(Debug, Serialize)]
pub struct Named {
    pub id: u64,
    /// The kind of a source, the field of a condition.
    pub kind: String,
    pub value: String,
    pub name: Option<String>,
    pub group: i64,
    pub private: bool,
    pub inherited: bool,
}

/// What a set is made of, as its owner sees it.
pub async fn composition(owner: u64, library: &Library, id: u64) -> laravel::Result<(Vec<Named>, Vec<Named>)> {
    let authors: Vec<u64> = library
        .sources_of(id)
        .filter(|source| source.kind == "author")
        .map(|source| source.key.parse())
        .chain(
            library
                .criteria_of(id)
                .filter(|row| row.field == "author")
                .map(|row| row.value.parse()),
        )
        .filter_map(Result::ok)
        .collect();
    let names: HashMap<String, String> = visible(owner, &authors)
        .await?
        .into_iter()
        .map(|person| (person.id.to_string(), person.name))
        .collect();
    let name_of = |kind: &str, value: &str| match kind {
        "author" => names.get(value).cloned(),
        "set" => value
            .parse()
            .ok()
            .and_then(|set| library.set(set))
            .map(|set| set.name.clone()),
        _ => None,
    };
    let sources = library
        .sources_of(id)
        .map(|source| Named {
            id: source.id,
            kind: source.kind.clone(),
            value: source.key.clone(),
            name: name_of(&source.kind, &source.key),
            group: 0,
            private: source.private,
            inherited: source.inherited,
        })
        .collect();
    let criteria = library
        .criteria_of(id)
        .map(|row| Named {
            id: row.id,
            kind: row.field.clone(),
            value: row.value.clone(),
            name: name_of(&row.field, &row.value),
            group: row.group_no,
            private: false,
            inherited: row.inherited,
        })
        .collect();

    Ok((sources, criteria))
}

/// What one post meets of a set.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tested {
    pub id: String,
    pub author: String,
    pub excerpt: String,
    pub sources: Vec<(Named, bool)>,
    pub criteria: Vec<(Named, bool)>,
    /// Within the days the set reaches back.
    pub window: bool,
    /// Muted, quieted or hidden by the reader themselves.
    pub muted: bool,
    /// Kept out by one of the reader's rules.
    pub ruled_out: bool,
    pub included: bool,
}

async fn holds(post: u64, wanted: Condition) -> laravel::Result<bool> {
    Post::query().filter(col("posts.id").eq(post) & wanted).exists().await
}

/// Tries a set on one post. `None` where the reader has no such set or may not read the post.
pub async fn test(owner: u64, id: u64, public_id: &str, apply: bool) -> laravel::Result<Option<Tested>> {
    let library = Library::of(owner).await?;
    let Some(resolved) = library.resolve(id) else {
        return Ok(None);
    };
    let slice = now();
    let Some(post) = Post::query()
        .filter(window::readable(owner, slice) & col("posts.public_id").eq(public_id.to_owned()))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let Some(author) = friends::summary(owner, post.author_id).await? else {
        return Ok(None);
    };
    let scope = Scope::reading(owner, apply, Some(resolved.clone())).await?;
    let (sources, criteria) = composition(owner, &library, id).await?;
    let mut met_sources = Vec::new();
    for source in sources {
        let wanted = match source.kind.as_str() {
            "author" => criterion("author", &source.value),
            "topic" => of_topics(vec![source.value.clone()]),
            _ => source
                .value
                .parse()
                .ok()
                .and_then(|child| library.resolve(child))
                .map_or_else(|| by(&[]), |child| child.condition(slice)),
        };
        let met = holds(post.id, wanted).await?;
        met_sources.push((source, met));
    }
    let mut met_criteria = Vec::new();
    for row in criteria {
        let met = holds(post.id, criterion(&row.kind, &row.value)).await?;
        met_criteria.push((row, met));
    }
    let subject = rules::subjects(owner, std::slice::from_ref(&post)).await?;
    let ruled_out = subject
        .first()
        .and_then(|subject| rules::decide(&scope.rules, Tab::Set, subject))
        .is_some_and(|(rule, _)| !rule.keep)
        && post.author_id != owner;
    let in_window = resolved.window_days == 0 || holds(post.id, window_of(resolved.window_days, slice)).await?;
    let muted = !holds(post.id, scope.unmuted(Tab::Set) & scope.unfolded(Tab::Set, false)).await?;
    let included = holds(post.id, resolved.condition(slice)).await? && !muted && !ruled_out;

    Ok(Some(Tested {
        id: post.public_id.clone(),
        author: author.name,
        excerpt: list::excerpt(&mentions::words(&post, owner).await?),
        sources: met_sources,
        criteria: met_criteria,
        window: in_window,
        muted,
        ruled_out,
        included,
    }))
}

fn window_of(days: i64, slice: Timestamp) -> Condition {
    col("posts.published_at").ge(slice - (days * 24).hours())
}

/// Gives a set a link by which its composition can be copied, or takes the link back.
pub async fn publish(owner: u64, id: u64, shared: bool) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(owner), async {
        let Some(mut set) = own(owner, id).await? else {
            return Ok(false);
        };
        if shared != set.share_token.is_some() {
            let token = shared.then(|| laravel::str::random(32));
            update!(set { share_token: token }).await?;
        }

        Ok(true)
    })
    .await
}

/// The set behind a link, unless a block stands between its owner and the viewer or the owner
/// is gone.
pub async fn shared(viewer: u64, token: &str) -> laravel::Result<Option<FeedSet>> {
    if token.is_empty() {
        return Ok(None);
    }

    FeedSet::query()
        .filter(col("feed_sets.share_token").eq(token.to_owned()))
        .filter(col("feed_sets.user_id").eq(viewer) | follows::around("feed_sets.user_id", viewer))
        .first()
        .await
}

/// What of a set others get: its public sources that are not kept private, as far as `viewer`
/// may see them, and the conditions that name nobody. Sets inside it stay the owner's.
#[derive(Debug, Default)]
pub struct Public {
    pub authors: Vec<PersonSummary>,
    pub topics: Vec<String>,
    pub criteria: Vec<(i64, String, String)>,
}

impl Public {
    fn sources(&self) -> Vec<(String, String, bool)> {
        self.authors
            .iter()
            .map(|person| ("author".to_owned(), person.id.to_string(), false))
            .chain(
                self.topics
                    .iter()
                    .map(|topic| ("topic".to_owned(), topic.clone(), false)),
            )
            .collect()
    }
}

pub async fn public_part(viewer: u64, set: &FeedSet) -> laravel::Result<Public> {
    let library = Library::of(set.user_id).await?;
    let offered = onboarding::offered_interests();
    let open = |source: &&FeedSetSource| !source.private;
    let authors: Vec<u64> = library
        .sources_of(set.id)
        .filter(open)
        .filter(|source| source.kind == "author")
        .filter_map(|source| source.key.parse().ok())
        .collect();

    Ok(Public {
        authors: visible(viewer, &authors).await?,
        topics: library
            .sources_of(set.id)
            .filter(open)
            .filter(|source| source.kind == "topic" && offered.contains(&source.key))
            .map(|source| source.key.clone())
            .collect(),
        criteria: library
            .criteria_of(set.id)
            .filter(|row| row.field != "author")
            .map(|row| (row.group_no, row.field.clone(), row.value.clone()))
            .collect(),
    })
}

/// Makes the viewer's own set from a shared one. Asked twice, it gives the same copy.
pub async fn copy(viewer: u64, token: &str, follow_updates: bool) -> laravel::Result<Option<Result<u64, Refused>>> {
    shared::then_changed(Source::Own(viewer), async {
        let Some(origin) = shared(viewer, token).await? else {
            return Ok(None);
        };
        let public = public_part(viewer, &origin).await?;
        db::transaction(async |_| {
            let held =
                FeedSet::first_where(FeedSet::user_id.eq(viewer) & col("feed_sets.forked_from_id").eq(origin.id));
            if let Some(held) = held.await? {
                return Ok(Some(Ok(held.id)));
            }
            if count_of(viewer).await? >= MAX_SETS {
                return Ok(Some(Err(Refused::TooMany)));
            }
            // Read again here: the picture may have changed since the link was looked at.
            let picture = FeedSet::find(origin.id).await?;
            let set = create!(FeedSet {
                user_id: viewer,
                cover_path: picture.as_ref().and_then(|set| set.cover_path.clone()),
                cover_alt: picture.and_then(|set| set.cover_alt),
                name: origin.name.clone(),
                description: origin.description.clone(),
                cover: origin.cover.clone(),
                match_all: origin.match_all,
                window_days: origin.window_days,
                forked_from_id: Some(origin.id),
                follow_updates: follow_updates,
                inherit_criteria: true,
                origin_revision: origin.revision,
                position: next_position(viewer).await?,
            })
            .await?;
            put(set.id, &public.sources(), &public.criteria, true).await?;

            Ok(Some(Ok(set.id)))
        })
        .await
    })
    .await
}

/// The set a copy came from, while it can still be seen.
pub async fn origin(viewer: u64, set: &FeedSet) -> laravel::Result<Option<FeedSet>> {
    let Some(from) = set.forked_from_id else {
        return Ok(None);
    };
    let found = FeedSet::query()
        .filter(FeedSet::id.eq(from))
        .filter(col("feed_sets.user_id").eq(viewer) | follows::around("feed_sets.user_id", viewer))
        .first()
        .await?;

    Ok(found.filter(|origin| origin.user_id == viewer || origin.share_token.is_some()))
}

/// Whether the one who put the original together changed it since it was last taken over.
pub async fn update_waits(viewer: u64, set: &FeedSet) -> laravel::Result<bool> {
    if !set.follow_updates {
        return Ok(false);
    }

    Ok(origin(viewer, set)
        .await?
        .is_some_and(|origin| origin.revision > set.origin_revision))
}

/// Takes over what changed in the original. What the reader added stays, what they took off
/// stays off, and conditions are left alone where they are not inherited. `false` where
/// nothing waits.
pub async fn apply_update(viewer: u64, id: u64) -> laravel::Result<Option<bool>> {
    shared::then_changed(Source::Own(viewer), async {
        let Some(set) = own(viewer, id).await? else {
            return Ok(None);
        };
        if !update_waits(viewer, &set).await? {
            return Ok(Some(false));
        }
        let Some(from) = origin(viewer, &set).await? else {
            return Ok(Some(false));
        };
        let public = public_part(viewer, &from).await?;
        let sources = public.sources();
        db::transaction(async |_| {
            let Some(mut set) = own(viewer, id).await? else {
                return Ok(None);
            };
            let library = Library::of(viewer).await?;
            let held: Vec<&FeedSetSource> = library.sources.iter().filter(|row| row.feed_set_id == id).collect();
            let offers = |row: &FeedSetSource| {
                sources
                    .iter()
                    .any(|(kind, key, _)| *kind == row.kind && *key == row.key)
            };
            for row in held.iter().filter(|row| row.inherited && !row.dropped && !offers(row)) {
                (*row).clone().delete().await?;
            }
            let new: Vec<_> = sources
                .iter()
                .filter(|(kind, key, _)| !held.iter().any(|row| row.kind == *kind && row.key == *key))
                .cloned()
                .collect();
            put(id, &new, &[], true).await?;
            if set.inherit_criteria {
                let held: Vec<&FeedSetCriterion> =
                    library.criteria.iter().filter(|row| row.feed_set_id == id).collect();
                let same = |row: &FeedSetCriterion, (group, field, value): &(i64, String, String)| {
                    row.group_no == *group && row.field == *field && row.value == *value
                };
                for row in held
                    .iter()
                    .filter(|row| row.inherited && !row.dropped && !public.criteria.iter().any(|new| same(row, new)))
                {
                    (*row).clone().delete().await?;
                }
                let new: Vec<_> = public
                    .criteria
                    .iter()
                    .filter(|new| !held.iter().any(|row| same(row, new)))
                    .cloned()
                    .collect();
                put(id, &[], &new, true).await?;
                update!(set {
                    match_all: from.match_all,
                    window_days: from.window_days,
                })
                .await?;
            }
            let revision = set.revision + 1;
            update!(set {
                origin_revision: from.revision,
                revision: revision,
            })
            .await?;

            Ok(Some(true))
        })
        .await
    })
    .await
}

/// Why a set shows nothing, one layer after another.
pub async fn why_empty(scope: &Scope, slice: Timestamp) -> laravel::Result<window::Empty> {
    let Some(set) = &scope.set else {
        return Ok(window::Empty::NoSources);
    };
    if !set.has_sources() {
        return Ok(window::Empty::NoSources);
    }
    let any = async |wanted: Condition| Post::query().filter(wanted).exists().await;
    let readable = || window::readable(scope.viewer, slice);
    if !any(readable() & set.sources()).await? {
        // An author named twice, further in as well, is still one person.
        let mut authors = set.all_authors();
        authors.sort_unstable();
        authors.dedup();
        let gone = visible(scope.viewer, &authors).await?.len() < authors.len()
            || (set.authors.is_empty() && set.topics.is_empty() && set.nested.is_empty());

        return Ok(if gone {
            window::Empty::Unavailable
        } else {
            window::Empty::Quiet
        });
    }
    if !any(readable() & set.matching(slice, false)).await? {
        return Ok(window::Empty::Criteria);
    }
    let held = || readable() & set.condition(slice);
    if !any(held()).await? {
        return Ok(window::Empty::Window);
    }
    if !any(held() & scope.unmuted(Tab::Set)).await? {
        return Ok(window::Empty::Muted);
    }
    if !any(held() & scope.allowed(Tab::Set)).await? {
        return Ok(window::Empty::Rules);
    }

    Ok(window::Empty::Quiet)
}

/// How many posts came out in each set since the reader last opened it, of those they would
/// be shown.
pub async fn new_counts(owner: u64, apply: bool) -> laravel::Result<HashMap<u64, u64>> {
    // Counted again once anything is published or corrected: the log's number is in the name.
    let what = format!("set-counts:{apply}:{}", super::sync::latest().await?);
    let sources = [Source::Own(owner), Source::Graph];

    shared::remember(owner, &what, &sources, shared::NUMBERS_MINUTES, || {
        count_new(owner, apply)
    })
    .await
}

async fn count_new(owner: u64, apply: bool) -> laravel::Result<HashMap<u64, u64>> {
    let library = Library::of(owner).await?;
    let mut found = HashMap::new();
    if library.sets.is_empty() {
        return Ok(found);
    }
    let today = rules::today(owner).await?;
    let mut scope = Scope::with_rules(owner, apply).await?;
    for set in library.sets.iter().filter(|set| !out_of_season(set, today)) {
        let Some(resolved) = library.resolve(set.id) else {
            continue;
        };
        scope.read_set(resolved).await?;
        let since = set.last_opened_at.unwrap_or(set.created_at);
        let at = now();
        let announced = col("posts.announce_at").gt(since)
            | (col("posts.announce_at").is_null() & col("posts.published_at").gt(since));
        let count = Post::query()
            .filter(
                window::readable(owner, at)
                    & scope.drawn(Tab::Set, at)
                    & scope.allowed(Tab::Set)
                    & scope.unfolded(Tab::Set, false)
                    & announced
                    & col("posts.author_id").ne(owner),
            )
            .count()
            .await?;
        found.insert(set.id, count);
    }

    Ok(found)
}

/// Whether the set waits for its season.
pub fn out_of_season(set: &FeedSet, today: Date) -> bool {
    set.hidden_until.is_some_and(|until| until > today)
}

/// Notes that the reader opened the set.
pub async fn opened(owner: u64, id: u64) -> laravel::Result<()> {
    if let Some(mut set) = own(owner, id).await? {
        update!(set {
            last_opened_at: Some(now()),
        })
        .await?;
        shared::changed(Source::Own(owner)).await?;
    }

    Ok(())
}

/// A post only one of two sets has.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Only {
    pub id: String,
    pub author: String,
    pub excerpt: String,
}

#[derive(Debug, Serialize)]
pub struct Side {
    pub id: u64,
    pub name: String,
    /// Posts in the days compared.
    pub total: u64,
    /// Of them, those the other does not have.
    pub unique: u64,
    pub only: Vec<Only>,
    /// The oldest post the set reaches.
    pub oldest: Option<Timestamp>,
    pub empty: Option<window::Empty>,
}

#[derive(Debug, Serialize)]
pub struct Day {
    pub day: String,
    pub first: u64,
    pub second: u64,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub first: Side,
    pub second: Side,
    /// Who writes in both.
    pub authors: Vec<PersonSummary>,
    /// By day, newest first, the days either has something.
    pub days: Vec<Day>,
    /// So many posts that not all the days could be looked through.
    pub capped: bool,
}

/// Two of the reader's sets beside each other, over the last weeks. `None` where one of them
/// is not theirs.
pub async fn compare(
    owner: u64,
    first: u64,
    second: u64,
    apply: bool,
    zone: &str,
) -> laravel::Result<Option<Comparison>> {
    let library = Library::of(owner).await?;
    let (Some(one), Some(two)) = (library.resolve(first), library.resolve(second)) else {
        return Ok(None);
    };
    let slice = now();
    let since = slice - (COMPARED_DAYS * 24).hours();
    let mut scope = Scope::with_rules(owner, apply).await?;
    let mut sides = Vec::new();
    let mut capped = false;
    let mut from = since;
    for resolved in [one, two] {
        let id = resolved.id;
        scope.read_set(resolved).await?;
        let held = window::readable(owner, slice)
            & scope.drawn(Tab::Set, slice)
            & scope.allowed(Tab::Set)
            & scope.unfolded(Tab::Set, false);
        let found: Vec<Post> = Post::query()
            .filter(held.clone() & col("posts.published_at").gt(since))
            .order_by(Post::published_at.desc())
            .order_by(Post::id.desc())
            .limit(COMPARED)
            .get()
            .await?
            .into_iter()
            .collect();
        // Where one side had to be cut short, both are compared from that moment on.
        if found.len() as u64 == COMPARED
            && let Some(oldest) = found.last().and_then(|post| post.published_at)
        {
            capped = true;
            from = from.max(oldest);
        }
        let oldest = Post::query()
            .filter(held)
            .order_by(Post::published_at)
            .first()
            .await?
            .and_then(|post| post.published_at);
        let empty = match oldest {
            Some(_) => None,
            None => Some(why_empty(&scope, slice).await?),
        };
        sides.push((id, found, oldest, empty));
    }
    for (_, found, ..) in &mut sides {
        found.retain(|post| post.published_at.is_some_and(|at| at >= from));
    }
    let ids = |found: &[Post]| found.iter().map(|post| post.id).collect::<Vec<_>>();
    let authors = |found: &[Post]| found.iter().map(|post| post.author_id).collect::<Vec<_>>();
    let both = [ids(&sides[0].1), ids(&sides[1].1)];
    let theirs = authors(&sides[1].1);
    let mut shared: Vec<u64> = authors(&sides[0].1)
        .into_iter()
        .filter(|author| theirs.contains(author))
        .collect();
    shared.sort_unstable();
    shared.dedup();

    let day = |post: &Post| {
        let at = post.published_at?;
        let zoned = at.in_tz(zone).or_else(|_| at.in_tz("UTC")).ok()?;

        Some(zoned.date().to_string())
    };
    let mut days: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for (place, (_, found, ..)) in sides.iter().enumerate() {
        for name in found.iter().filter_map(day) {
            let counts = days.entry(name).or_default();
            match place {
                0 => counts.0 += 1,
                _ => counts.1 += 1,
            }
        }
    }

    let mut told = Vec::new();
    for (place, (id, found, oldest, empty)) in sides.into_iter().enumerate() {
        let other = &both[1 - place];
        let mine: Vec<&Post> = found.iter().filter(|post| !other.contains(&post.id)).collect();
        let mut only = Vec::new();
        for post in mine.iter().take(LISTED) {
            if let Some(author) = friends::summary(owner, post.author_id).await? {
                only.push(Only {
                    id: post.public_id.clone(),
                    author: author.name,
                    excerpt: list::excerpt(&mentions::words(post, owner).await?),
                });
            }
        }
        told.push(Side {
            id,
            name: library.set(id).map(|set| set.name.clone()).unwrap_or_default(),
            total: found.len() as u64,
            unique: mine.len() as u64,
            only,
            oldest,
            empty,
        });
    }
    let (Some(two), Some(one)) = (told.pop(), told.pop()) else {
        return Ok(None);
    };

    Ok(Some(Comparison {
        first: one,
        second: two,
        authors: friends::summaries(owner, &shared).await?,
        days: days
            .into_iter()
            .rev()
            .map(|(day, (first, second))| Day { day, first, second })
            .collect(),
        capped,
    }))
}
