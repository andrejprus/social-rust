//! People search. Every condition is part of the query, so that what a person keeps to
//! themselves is never matched, counted or paginated.

use laravel::db::{self, Condition, col};
use laravel::str::Str;
use serde::Serialize;

use super::graph;
use super::words::fold;
use crate::domain::background::{self, shared_with};
use crate::domain::friends::{self, PersonSummary, shown_to, summaries};
use crate::domain::privacy::profile::ProfilePart;
use crate::domain::privacy::scope::Memberships;
use crate::domain::scroll::Scrolled;
use crate::domain::{accounts, circles};
use crate::models::User;

const PER_PAGE: u64 = 20;
/// Words of a query that are looked for.
const MAX_WORDS: usize = 6;
/// Below this, the number found by a detail of a profile is not told.
pub const SMALL_GROUP: u64 = 5;

/// What is looked for, as it comes from the address. An empty one asks nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    pub q: String,
    pub city: String,
    pub region: String,
    pub institution: String,
    pub faculty: String,
    /// The years of study, either end.
    pub year_from: String,
    pub year_to: String,
    /// A native language.
    pub language: String,
    /// One of the viewer's circles.
    pub circle: String,
    /// `second` for friends of friends only.
    pub reach: String,
    /// `hide` to leave the viewer's friends out.
    pub friends: String,
}

impl Filters {
    /// Whether anything narrows the search. Nobody is listed for asking nothing.
    pub fn is_empty(&self) -> bool {
        [
            &self.q,
            &self.city,
            &self.region,
            &self.institution,
            &self.faculty,
            &self.year_from,
            &self.year_to,
            &self.language,
            &self.circle,
            &self.reach,
        ]
        .into_iter()
        .all(|value| value.trim().is_empty())
    }

    /// Whether a detail people choose to show takes part, so that a small number could point
    /// at somebody.
    fn by_detail(&self) -> bool {
        [
            &self.city,
            &self.region,
            &self.institution,
            &self.faculty,
            &self.year_from,
            &self.year_to,
            &self.language,
        ]
        .into_iter()
        .any(|value| !value.trim().is_empty())
    }
}

fn nothing() -> Condition {
    db::any(std::iter::empty::<Condition>())
}

/// Who can be found at all: an account that shows its card to the viewer, with no block
/// either way, and never the viewer.
pub(super) fn findable(viewer: u64) -> Condition {
    col("users.id").ne(viewer) & accounts::visible() & shown_to("users.id", viewer)
}

/// Every word of `text` begins a word of the name, in any order. The Latin spelling counts
/// only where limited mode does not keep it back.
fn named(viewer: u64, text: &str) -> Condition {
    let words: Vec<&str> = text
        .split(' ')
        .filter(|word| !word.is_empty())
        .take(MAX_WORDS)
        .collect();
    if words.is_empty() {
        return nothing();
    }
    let limited = db::table("privacy_settings")
        .select(["user_id"])
        .filter(col("privacy_settings.limited_mode").eq(true));
    let spelling = col("name_tokens.source").eq("name")
        | !col("name_tokens.user_id").is_in(limited)
        | Memberships::of("name_tokens.user_id", viewer).friend;

    words.into_iter().fold(col("users.id").is_not_null(), |all, word| {
        let rows = db::table("name_tokens")
            .select(["user_id"])
            .filter(col("name_tokens.token").ge(word))
            .filter(col("name_tokens.token").lt(format!("{word}\u{10FFFF}")))
            .filter(spelling.clone());

        all & col("users.id").is_in(rows)
    })
}

fn by_handle(handle: &str) -> Condition {
    col("users.id").is_in(
        db::table("profiles")
            .select(["user_id"])
            .filter(col("profiles.handle").eq(handle.to_lowercase())),
    )
}

/// The Latin spelling also looked for, where it differs from what was typed.
pub fn latin_variant(query: &str) -> Option<String> {
    let typed = fold(query);
    let latin = fold(&query.ascii());

    (!latin.is_empty() && latin != typed).then_some(latin)
}

/// The name, or with `@` or as a whole the exact handle.
fn matching_query(viewer: u64, query: &str) -> Condition {
    if let Some(handle) = query.strip_prefix('@') {
        return by_handle(handle);
    }
    let mut found = named(viewer, &fold(query)) | by_handle(query);
    if let Some(latin) = latin_variant(query) {
        found |= named(viewer, &latin);
    }

    found
}

fn studied(viewer: u64, filters: &Filters) -> Condition {
    let mut rows = db::table("study_periods").select(["user_id"]).filter(shared_with(
        "study_periods.user_id",
        ProfilePart::Education,
        viewer,
    ));
    for (column, text) in [
        ("study_periods.institution_key", &filters.institution),
        ("study_periods.faculty_key", &filters.faculty),
    ] {
        if !text.trim().is_empty() {
            if fold(text).is_empty() {
                return nothing();
            }
            rows = rows.filter(col(column).starts_with(fold(text)));
        }
    }
    let year = |text: &str| (!text.trim().is_empty()).then(|| text.trim().parse::<i64>());
    // The period asked for and the one studied have at least a year in common.
    match year(&filters.year_from) {
        Some(Ok(from)) => {
            rows = rows.filter(col("study_periods.to_year").is_null() | col("study_periods.to_year").ge(from));
        }
        Some(Err(_)) => return nothing(),
        None => {}
    }
    match year(&filters.year_to) {
        Some(Ok(to)) => rows = rows.filter(col("study_periods.from_year").le(to)),
        Some(Err(_)) => return nothing(),
        None => {}
    }

    col("users.id").is_in(rows)
}

async fn matching(viewer: u64, filters: &Filters) -> laravel::Result<Condition> {
    let mut wanted = findable(viewer);
    let query = filters.q.trim();
    if !query.is_empty() {
        wanted &= matching_query(viewer, query);
    }
    if !filters.city.trim().is_empty() {
        wanted &= background::living_in("users.id", viewer, &filters.city);
    }
    if !filters.region.trim().is_empty() {
        wanted &= background::living_in_region("users.id", viewer, &filters.region);
    }
    let study = [
        &filters.institution,
        &filters.faculty,
        &filters.year_from,
        &filters.year_to,
    ];
    if study.iter().any(|value| !value.trim().is_empty()) {
        wanted &= studied(viewer, filters);
    }
    if !filters.language.is_empty() {
        let rows = db::table("user_languages")
            .select(["user_id"])
            .filter(col("user_languages.code").eq(filters.language.as_str()))
            .filter(col("user_languages.native").eq(true))
            .filter(shared_with("user_languages.user_id", ProfilePart::Languages, viewer));
        wanted &= col("users.id").is_in(rows);
    }
    if !filters.circle.is_empty() {
        wanted &= match filters.circle.parse() {
            Ok(circle) => circles::in_circle("users.id", viewer, circle),
            Err(_) => nothing(),
        };
    }
    if filters.reach == "second" {
        let ids: Vec<u64> = graph::visible_links(viewer).await?.into_keys().collect();
        wanted &= col("users.id").is_in(ids);
    }
    if filters.friends == "hide" {
        wanted &= !friends::ids_condition("users.id", viewer);
    }

    Ok(wanted)
}

/// How many were found, or that there are too few to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    pub count: u64,
    pub few: bool,
}

pub async fn count(viewer: u64, filters: &Filters) -> laravel::Result<Found> {
    let count = match filters.is_empty() {
        true => 0,
        false => User::query().filter(matching(viewer, filters).await?).count().await?,
    };
    let few = filters.by_detail() && count > 0 && count < SMALL_GROUP;

    Ok(Found {
        count: if few { 0 } else { count },
        few,
    })
}

/// A stretch of those found, by name.
pub async fn page(viewer: u64, filters: &Filters, cursor: Option<String>) -> laravel::Result<Scrolled<PersonSummary>> {
    if filters.is_empty() {
        return Ok(Scrolled {
            data: Vec::new(),
            current: cursor,
            next: None,
        });
    }
    let rows = User::query()
        .filter(matching(viewer, filters).await?)
        .order_by(User::name)
        .order_by(User::id)
        .cursor_paginate(PER_PAGE)
        .cursor(cursor.as_deref())
        .await?;
    let next = rows.next_cursor();
    let ids: Vec<u64> = rows.into_items().iter().map(|user| user.id).collect();

    Ok(Scrolled {
        data: summaries(viewer, &ids).await?,
        current: cursor,
        next,
    })
}
