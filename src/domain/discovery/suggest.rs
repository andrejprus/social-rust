//! People somebody may know. Every reason is read from what the other person shows to the
//! viewer, so that a closed detail neither names a reason nor moves anybody up.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use laravel::db::{self, col};
use laravel::inertia::{ProvidesScrollMetadata, ScrollMetadata};
use laravel::model::update;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use serde::Serialize;

use super::{graph, search};
use crate::domain::background::shared_with;
use crate::domain::friends::{self, PersonSummary, requests, summaries};
use crate::domain::privacy::profile::ProfilePart;
use crate::domain::{blocking, navigation};
use crate::models::{
    Employment, FriendRequest, RelationshipPref, Residence, StudyPeriod, SuggestionPause, User, UserInterest,
    UserLanguage,
};

const PER_PAGE: usize = 6;
/// Suggestions keep those from this age on apart from those below it.
const ADULT_AGE: i64 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Mutual,
    City,
    Institution,
    Work,
    Interests,
    Language,
    Profession,
}

/// Why somebody is suggested, in what both sides have in common.
#[derive(Clone, Debug, Serialize)]
pub struct Reason {
    pub kind: Kind,
    pub count: usize,
    pub values: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Suggestion {
    #[serde(flatten)]
    pub person: PersonSummary,
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Serialize)]
pub struct Suggestions {
    pub data: Vec<Suggestion>,
    #[serde(skip)]
    pub current: Option<String>,
    #[serde(skip)]
    pub next: Option<String>,
}

impl ProvidesScrollMetadata for Suggestions {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors("suggested", None, self.next.clone(), self.current.clone())
    }
}

type Found = BTreeMap<u64, BTreeMap<Kind, BTreeSet<String>>>;

fn add(found: &mut Found, person: u64, kind: Kind, value: &str) {
    found
        .entry(person)
        .or_default()
        .entry(kind)
        .or_default()
        .insert(value.to_owned());
}

/// What the viewer has in common with others, as far as those others show it.
async fn in_common(viewer: u64) -> laravel::Result<Found> {
    let mut found = Found::new();

    let cities: Vec<String> = Residence::query()
        .filter(Residence::user_id.eq(viewer) & Residence::to_year.is_null())
        .get()
        .await?
        .iter()
        .map(|row| row.city_key.clone())
        .collect();
    let rows = Residence::query()
        .filter(Residence::city_key.is_in(cities) & Residence::user_id.ne(viewer))
        .filter(Residence::to_year.is_null())
        .filter(shared_with("residences.user_id", ProfilePart::City, viewer))
        .get()
        .await?;
    for row in rows.iter() {
        add(&mut found, row.user_id, Kind::City, &row.city);
    }

    let institutions: Vec<String> = StudyPeriod::query()
        .filter(StudyPeriod::user_id.eq(viewer))
        .get()
        .await?
        .iter()
        .map(|row| row.institution_key.clone())
        .collect();
    let rows = StudyPeriod::query()
        .filter(StudyPeriod::institution_key.is_in(institutions) & StudyPeriod::user_id.ne(viewer))
        .filter(shared_with("study_periods.user_id", ProfilePart::Education, viewer))
        .get()
        .await?;
    for row in rows.iter() {
        add(&mut found, row.user_id, Kind::Institution, &row.institution);
    }

    let employers: Vec<String> = Employment::query()
        .filter(Employment::user_id.eq(viewer))
        .get()
        .await?
        .iter()
        .map(|row| row.organization_key.clone())
        .collect();
    let rows = Employment::query()
        .filter(Employment::organization_key.is_in(employers) & Employment::user_id.ne(viewer))
        .filter(shared_with("employments.user_id", ProfilePart::Work, viewer))
        .get()
        .await?;
    for row in rows.iter() {
        add(&mut found, row.user_id, Kind::Work, &row.organization);
    }

    let interests: Vec<String> = UserInterest::query()
        .filter(UserInterest::user_id.eq(viewer))
        .get()
        .await?
        .iter()
        .map(|row| row.interest.clone())
        .collect();
    let rows = UserInterest::query()
        .filter(UserInterest::interest.is_in(interests) & UserInterest::user_id.ne(viewer))
        .filter(shared_with("user_interests.user_id", ProfilePart::Interests, viewer))
        .get()
        .await?;
    for row in rows.iter() {
        add(&mut found, row.user_id, Kind::Interests, &row.interest);
    }

    let native: Vec<String> = UserLanguage::query()
        .filter(UserLanguage::user_id.eq(viewer) & UserLanguage::native.eq(true))
        .get()
        .await?
        .iter()
        .map(|row| row.code.clone())
        .collect();
    let rows = UserLanguage::query()
        .filter(UserLanguage::code.is_in(native) & UserLanguage::user_id.ne(viewer))
        .filter(UserLanguage::native.eq(true))
        .filter(shared_with("user_languages.user_id", ProfilePart::Languages, viewer))
        .get()
        .await?;
    for row in rows.iter() {
        add(&mut found, row.user_id, Kind::Language, &row.code);
    }

    // Matching by profession is off for whoever turned it off, on either side.
    let own: Vec<Option<String>> = db::table("profiles")
        .filter(col("profiles.user_id").eq(viewer))
        .filter(col("profiles.suggest_by_profession").eq(true))
        .pluck("profession_key")
        .await?;
    if let Some(Some(profession)) = own.into_iter().next() {
        let others: Vec<u64> = db::table("profiles")
            .filter(col("profiles.profession_key").eq(profession))
            .filter(col("profiles.suggest_by_profession").eq(true))
            .filter(col("profiles.user_id").ne(viewer))
            .filter(shared_with("profiles.user_id", ProfilePart::Profession, viewer))
            .pluck("user_id")
            .await?;
        for other in others {
            add(&mut found, other, Kind::Profession, "");
        }
    }

    for (other, shared) in graph::visible_links(viewer).await? {
        for friend in shared {
            add(&mut found, other, Kind::Mutual, &friend.to_string());
        }
    }

    Ok(found)
}

/// Those never to be suggested: asked already, turned away or set aside for a while.
async fn set_aside(viewer: u64) -> laravel::Result<BTreeSet<u64>> {
    let mut aside = BTreeSet::new();

    let asked = FriendRequest::query()
        .filter(FriendRequest::min_user_id.eq(viewer) | FriendRequest::max_user_id.eq(viewer))
        .filter(col("friend_requests.status").eq("pending"))
        .filter(col("friend_requests.expires_at").gt(laravel::now()))
        .get()
        .await?;
    for row in asked.iter() {
        aside.extend([row.min_user_id, row.max_user_id]);
    }

    let hidden = RelationshipPref::query()
        .filter(RelationshipPref::owner_id.eq(viewer) & RelationshipPref::hide_suggestion.eq(true))
        .get()
        .await?;
    aside.extend(hidden.iter().map(|row| row.other_id));

    let paused = SuggestionPause::query()
        .filter(SuggestionPause::min_user_id.eq(viewer) | SuggestionPause::max_user_id.eq(viewer))
        .filter(col("suggestion_pauses.until").gt(requests::today()))
        .get()
        .await?;
    for row in paused.iter() {
        aside.extend([row.min_user_id, row.max_user_id]);
    }

    Ok(aside)
}

/// The latest birth date of an adult today.
fn adult_born_by(today: Date) -> Date {
    today.checked_sub(ADULT_AGE.years()).unwrap_or(today)
}

/// Where somebody stands in the order: more reasons first, and among equals by a shuffle that
/// stays put for as long as `seed` does.
type Place = (u64, u64, u64);

fn place(seed: &str, person: u64, reasons: &BTreeMap<Kind, BTreeSet<String>>) -> Place {
    let mutual = reasons.get(&Kind::Mutual).map_or(0, |shared| shared.len().min(5));
    let others = reasons.len() - usize::from(mutual > 0);
    let rank = (mutual * 2 + others) as u64;
    // Fixed keys: the same seed shuffles the same way in every process.
    let mut hasher = DefaultHasher::new();
    (seed, person).hash(&mut hasher);

    (u64::MAX - rank, hasher.finish(), person)
}

fn parse(cursor: &str) -> Option<Place> {
    let mut parts = cursor.split('.').map(str::parse::<u64>);

    Some((parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?))
}

/// Whether suggestions can be made for somebody born then. Without a birth date the age group
/// is unknown, and nobody of an unknown group is suggested or is given suggestions.
pub fn possible(born: Option<Date>) -> bool {
    born.is_some()
}

pub async fn page(viewer: u64, born: Option<Date>, seed: &str, cursor: Option<String>) -> laravel::Result<Suggestions> {
    let mut suggestions = Suggestions {
        data: Vec::new(),
        current: cursor.clone(),
        next: None,
    };
    let Some(born) = born.filter(|_| navigation::enabled("people")) else {
        return Ok(suggestions);
    };
    let mut found = in_common(viewer).await?;
    for person in set_aside(viewer).await? {
        found.remove(&person);
    }

    let cutoff = adult_born_by(requests::today());
    let group = if born <= cutoff {
        col("users.birth_date").le(cutoff)
    } else {
        col("users.birth_date").gt(cutoff)
    };
    let allowed: BTreeSet<u64> = User::query()
        .filter(User::id.is_in(found.keys().copied().collect::<Vec<_>>()))
        .filter(search::findable(viewer))
        .filter(!friends::ids_condition("users.id", viewer))
        .filter(!col("users.id").is_in(blocking::quieted_ids(viewer)))
        .filter(group)
        .get()
        .await?
        .iter()
        .map(|user| user.id)
        .collect();

    let after = cursor.as_deref().and_then(parse);
    let mut ordered: Vec<Place> = found
        .iter()
        .filter(|(person, _)| allowed.contains(person))
        .map(|(person, reasons)| place(seed, *person, reasons))
        .filter(|at| after.is_none_or(|after| *at > after))
        .collect();
    ordered.sort_unstable();
    if ordered.len() > PER_PAGE {
        ordered.truncate(PER_PAGE);
        suggestions.next = ordered.last().map(|(a, b, c)| format!("{a}.{b}.{c}"));
    }

    let ids: Vec<u64> = ordered.iter().map(|at| at.2).collect();
    let mut reasons: HashMap<u64, Vec<Reason>> = ids
        .iter()
        .filter_map(|id| found.remove(id).map(|reasons| (*id, reasons)))
        .map(|(id, reasons)| {
            let reasons = reasons
                .into_iter()
                .map(|(kind, values)| Reason {
                    kind,
                    count: values.len(),
                    // Which friends are shared stays with their lists; only how many is told.
                    values: match kind {
                        Kind::Mutual | Kind::Profession => Vec::new(),
                        _ => values.into_iter().collect(),
                    },
                })
                .collect();

            (id, reasons)
        })
        .collect();
    suggestions.data = summaries(viewer, &ids)
        .await?
        .into_iter()
        .map(|person| Suggestion {
            reasons: reasons.remove(&person.id).unwrap_or_default(),
            person,
        })
        .collect();

    Ok(suggestions)
}

/// Whether `viewer` can see `other` at all, so that setting them aside tells nothing.
async fn exists(viewer: u64, other: u64) -> laravel::Result<bool> {
    User::query()
        .filter(User::id.eq(other))
        .filter(search::findable(viewer))
        .exists()
        .await
}

/// Never suggests `other` to `viewer` again.
pub async fn hide(viewer: u64, other: u64) -> laravel::Result<bool> {
    if !exists(viewer, other).await? {
        return Ok(false);
    }
    let mut row = friends::pref_row(viewer, other).await?;
    update!(row { hide_suggestion: true }).await?;

    Ok(true)
}

/// Keeps the two out of each other's suggestions for a year.
pub async fn pause(viewer: u64, other: u64) -> laravel::Result<bool> {
    if !exists(viewer, other).await? {
        return Ok(false);
    }
    let (min, max) = friends::pair(viewer, other);
    let until = requests::today()
        .checked_add(1_i64.year())
        .unwrap_or_else(|_| requests::today());
    db::table("suggestion_pauses")
        .upsert(
            db::values! {
                min_user_id: min,
                max_user_id: max,
                until: until,
                created_at: laravel::now(),
                updated_at: laravel::now(),
            },
            ["min_user_id", "max_user_id"],
            ["until", "updated_at"],
        )
        .await?;

    Ok(true)
}
