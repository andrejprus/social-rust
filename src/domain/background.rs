//! The details of a profile beyond the basic four: where somebody lives, studied and worked,
//! their profession, languages and interests. Each kind has one audience, kept and decided
//! like every other part of the profile.

use std::collections::HashMap;

use laravel::db::{self, Condition, col};
use laravel::lang;
use laravel::model::{create, update};
use serde::Serialize;

use crate::domain::discovery::words::fold;
use crate::domain::onboarding;
use crate::domain::posts::LANGUAGES;
use crate::domain::privacy::profile::{Exceptions, ProfilePart, ProfileRules, stored};
use crate::domain::privacy::reach::{self, Widening};
use crate::domain::privacy::{Relation, scope};
use crate::domain::profiles;
use crate::models::{Audience, Employment, Profile, Residence, StudyPeriod, UserInterest, UserLanguage};

/// The most entries of one kind a profile holds.
pub const MAX_ENTRIES: u64 = 20;
pub const STAGES: [&str; 2] = ["school", "university"];

/// One kind of detail as a visitor reads it.
#[derive(Debug, Serialize)]
pub struct Detail {
    pub part: &'static str,
    pub values: Vec<String>,
}

/// What a profile holds, as its owner edits it.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    pub cities: Vec<Entry>,
    pub studies: Vec<Entry>,
    pub jobs: Vec<Entry>,
    pub languages: Vec<Entry>,
    pub interests: Vec<String>,
}

/// One entry, written out. `current` marks where somebody lives or works now.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: u64,
    pub text: String,
    pub current: bool,
}

fn years(from: Option<i64>, to: Option<i64>) -> String {
    match (from, to) {
        (Some(from), Some(to)) => format!(" ({from}–{to})"),
        (Some(from), None) => format!(" ({})", lang::get!("background.since", year = from)),
        (None, Some(to)) => format!(" ({})", lang::get!("background.until", year = to)),
        (None, None) => String::new(),
    }
}

fn joined(parts: [Option<&str>; 3]) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

async fn cities(user: u64) -> laravel::Result<Vec<Entry>> {
    let rows = Residence::query()
        .filter(Residence::user_id.eq(user))
        .order_by(Residence::id)
        .get()
        .await?;
    let mut entries: Vec<Entry> = rows
        .iter()
        .map(|row| Entry {
            id: row.id,
            text: joined([Some(&row.city), row.region.as_deref(), row.country.as_deref()])
                + &years(row.from_year, row.to_year),
            current: row.to_year.is_none(),
        })
        .collect();
    // Where they live now comes first.
    entries.sort_by_key(|entry| !entry.current);

    Ok(entries)
}

async fn studies(user: u64) -> laravel::Result<Vec<Entry>> {
    let rows = StudyPeriod::query()
        .filter(StudyPeriod::user_id.eq(user))
        .order_by(StudyPeriod::from_year)
        .order_by(StudyPeriod::id)
        .get()
        .await?;

    Ok(rows
        .iter()
        .map(|row| Entry {
            id: row.id,
            text: joined([Some(&row.institution), row.faculty.as_deref(), None]) + &years(row.from_year, row.to_year),
            current: false,
        })
        .collect())
}

async fn jobs(user: u64) -> laravel::Result<Vec<Entry>> {
    let rows = Employment::query()
        .filter(Employment::user_id.eq(user))
        .order_by(Employment::from_year.desc())
        .order_by(Employment::id)
        .get()
        .await?;

    Ok(rows
        .iter()
        .map(|row| Entry {
            id: row.id,
            text: joined([row.title.as_deref(), Some(&row.organization), None]) + &years(row.from_year, row.to_year),
            current: row.to_year.is_none(),
        })
        .collect())
}

async fn languages(user: u64) -> laravel::Result<Vec<Entry>> {
    let rows = UserLanguage::query()
        .filter(UserLanguage::user_id.eq(user))
        .order_by(UserLanguage::native.desc())
        .order_by(UserLanguage::code)
        .get()
        .await?;

    Ok(rows
        .iter()
        .map(|row| {
            let name = lang::get!(format!("language.{}", row.code).as_str());

            Entry {
                id: row.id,
                text: match row.native {
                    true => lang::get!("background.native_language", language = name),
                    false => name,
                },
                current: row.native,
            }
        })
        .collect())
}

/// The interests the portal still offers, by key.
pub async fn interests(user: u64) -> laravel::Result<Vec<String>> {
    let offered = onboarding::offered_interests();

    Ok(UserInterest::query()
        .filter(UserInterest::user_id.eq(user))
        .order_by(UserInterest::interest)
        .get()
        .await?
        .iter()
        .map(|row| row.interest.clone())
        .filter(|key| offered.contains(key))
        .collect())
}

pub async fn held(user: u64) -> laravel::Result<Held> {
    Ok(Held {
        cities: cities(user).await?,
        studies: studies(user).await?,
        jobs: jobs(user).await?,
        languages: languages(user).await?,
        interests: interests(user).await?,
    })
}

/// Rows whose `column` holds somebody who lets `viewer` see this kind of detail. Whatever
/// filters, counts or suggests by a detail narrows with it first.
pub fn shared_with(column: &str, part: ProfilePart, viewer: u64) -> Condition {
    col(column).is_in(
        db::table("profiles")
            .select(["user_id"])
            .filter(scope::readable_part(part, viewer)),
    )
}

/// Whose city, as `viewer` may see it, begins with `text`: where they live now.
pub fn living_in(column: &str, viewer: u64, text: &str) -> Condition {
    let rows = db::table("residences")
        .select(["user_id"])
        .filter(col("residences.city_key").starts_with(fold(text)))
        .filter(col("residences.to_year").is_null())
        .filter(shared_with("residences.user_id", ProfilePart::City, viewer));

    named(column, text, rows)
}

/// The same by the region they live in.
pub fn living_in_region(column: &str, viewer: u64, text: &str) -> Condition {
    let rows = db::table("residences")
        .select(["user_id"])
        .filter(col("residences.region_key").starts_with(fold(text)))
        .filter(col("residences.to_year").is_null())
        .filter(shared_with("residences.user_id", ProfilePart::City, viewer));

    named(column, text, rows)
}

/// Who worked before, as `viewer` may see it, at an organization beginning with `text`.
pub fn once_at(column: &str, viewer: u64, text: &str) -> Condition {
    let rows = db::table("employments")
        .select(["user_id"])
        .filter(col("employments.organization_key").starts_with(fold(text)))
        .filter(col("employments.to_year").is_not_null())
        .filter(shared_with("employments.user_id", ProfilePart::Work, viewer));

    named(column, text, rows)
}

/// Text with no letter or digit in it names nothing, and so matches nobody.
fn named(column: &str, text: &str, rows: db::Builder) -> Condition {
    if fold(text).is_empty() {
        return db::any(std::iter::empty::<Condition>());
    }

    col(column).is_in(rows)
}

/// The schools of `people` that `viewer` may see, by person.
pub async fn schools(viewer: u64, people: &[u64]) -> laravel::Result<HashMap<u64, Vec<String>>> {
    let rows = StudyPeriod::query()
        .filter(StudyPeriod::user_id.is_in(people.to_vec()))
        .filter(StudyPeriod::stage.eq("school"))
        .filter(shared_with("study_periods.user_id", ProfilePart::Education, viewer))
        .order_by(StudyPeriod::institution)
        .get()
        .await?;
    let mut found: HashMap<u64, Vec<String>> = HashMap::new();
    for row in rows.iter() {
        let names = found.entry(row.user_id).or_default();
        if !names.contains(&row.institution) {
            names.push(row.institution.clone());
        }
    }

    Ok(found)
}

/// The details `relation` may see. Nothing is read of a kind that is closed to them.
pub async fn shown(profile: &Profile, rules: &ProfileRules, relation: &Relation) -> laravel::Result<Vec<Detail>> {
    let user = profile.user_id;
    let mut details = Vec::new();
    for part in ProfilePart::DETAILS {
        if !rules.decide(part, relation).allowed {
            continue;
        }
        let texts = |entries: Vec<Entry>| entries.into_iter().map(|entry| entry.text).collect::<Vec<_>>();
        let values = match part {
            ProfilePart::City => texts(cities(user).await?),
            ProfilePart::Education => texts(studies(user).await?),
            ProfilePart::Work => texts(jobs(user).await?),
            ProfilePart::Profession => profile.profession.clone().into_iter().collect(),
            ProfilePart::Languages => texts(languages(user).await?),
            ProfilePart::Interests => interests(user)
                .await?
                .iter()
                .map(|key| lang::get!(format!("interest.{key}").as_str()))
                .collect(),
            _ => Vec::new(),
        };
        if !values.is_empty() {
            details.push(Detail {
                part: part.key(),
                values,
            });
        }
    }

    Ok(details)
}

/// The owner's choices besides the entries.
pub struct Choices {
    pub audiences: [Audience; 6],
    pub profession: Option<String>,
    pub interests: Vec<String>,
    pub suggest_by_profession: bool,
}

pub enum Change {
    Done,
    UnknownInterest,
    Widens(Widening),
    NoProfile,
}

/// Saves the audiences, profession and interests. Showing anything to somebody new needs
/// `confirmed`.
pub async fn save(user: u64, choices: Choices, confirmed: bool) -> laravel::Result<Change> {
    let offered = onboarding::offered_interests();
    if choices.interests.iter().any(|key| !offered.contains(key)) {
        return Ok(Change::UnknownInterest);
    }
    let mut chosen = choices.interests.clone();
    chosen.sort();
    chosen.dedup();

    db::transaction(async |_| {
        let Some(mut profile) = profiles::find(user).await? else {
            return Ok(Change::NoProfile);
        };
        let [city, education, work, profession, spoken, liked] = choices.audiences.map(Audience::as_str);
        if !confirmed {
            let exceptions = Exceptions::of(user).await?;
            let kept = stored(&profile);
            let before = ProfileRules::new(kept).except(&exceptions);
            let mut next = kept;
            next[4..].copy_from_slice(&[city, education, work, profession, spoken, liked]);
            let after = ProfileRules::new(next).except(&exceptions);
            let widening = reach::widening(user, &before, &after, false).await?;
            if !widening.is_empty() {
                return Ok(Change::Widens(widening));
            }
        }
        let trade = choices
            .profession
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty());
        update!(profile {
            city_audience: city,
            education_audience: education,
            work_audience: work,
            profession_audience: profession,
            languages_audience: spoken,
            interests_audience: liked,
            profession: trade.map(str::to_owned),
            profession_key: trade.map(fold),
            suggest_by_profession: choices.suggest_by_profession,
        })
        .await?;
        UserInterest::query()
            .filter(UserInterest::user_id.eq(user) & !UserInterest::interest.is_in(chosen.clone()))
            .delete()
            .await?;
        for key in &chosen {
            UserInterest::first_or_create(
                UserInterest::user_id.eq(user) & UserInterest::interest.eq(key.as_str()),
                create!(UserInterest {
                    user_id: user,
                    interest: key,
                }),
            )
            .await?;
        }

        Ok(Change::Done)
    })
    .await
}

/// One entry to add, as the form gives it.
pub enum New {
    City {
        city: String,
        region: Option<String>,
        country: Option<String>,
        from_year: Option<i64>,
        to_year: Option<i64>,
    },
    Study {
        stage: String,
        institution: String,
        faculty: Option<String>,
        from_year: Option<i64>,
        to_year: Option<i64>,
    },
    Job {
        organization: String,
        title: Option<String>,
        from_year: Option<i64>,
        to_year: Option<i64>,
    },
    Language {
        code: String,
        native: bool,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    Done,
    /// The end is before the start.
    Backwards,
    Full,
    UnknownLanguage,
}

fn filled(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn backwards(from: Option<i64>, to: Option<i64>) -> bool {
    from.zip(to).is_some_and(|(from, to)| to < from)
}

pub async fn add(user: u64, entry: New) -> laravel::Result<Added> {
    db::transaction(async |_| {
        match entry {
            New::City {
                city,
                region,
                country,
                from_year,
                to_year,
            } => {
                if backwards(from_year, to_year) {
                    return Ok(Added::Backwards);
                }
                if Residence::query().filter(Residence::user_id.eq(user)).count().await? >= MAX_ENTRIES {
                    return Ok(Added::Full);
                }
                let (city, region) = (city.trim().to_owned(), filled(region));
                create!(Residence {
                    user_id: user,
                    city_key: fold(&city),
                    region_key: region.as_deref().map(fold),
                    city: city,
                    region: region,
                    country: filled(country),
                    from_year: from_year,
                    to_year: to_year,
                })
                .await?;
            }
            New::Study {
                stage,
                institution,
                faculty,
                from_year,
                to_year,
            } => {
                if backwards(from_year, to_year) {
                    return Ok(Added::Backwards);
                }
                if StudyPeriod::query()
                    .filter(StudyPeriod::user_id.eq(user))
                    .count()
                    .await?
                    >= MAX_ENTRIES
                {
                    return Ok(Added::Full);
                }
                let (institution, faculty) = (institution.trim().to_owned(), filled(faculty));
                create!(StudyPeriod {
                    user_id: user,
                    stage: stage,
                    institution_key: fold(&institution),
                    faculty_key: faculty.as_deref().map(fold),
                    institution: institution,
                    faculty: faculty,
                    from_year: from_year,
                    to_year: to_year,
                })
                .await?;
            }
            New::Job {
                organization,
                title,
                from_year,
                to_year,
            } => {
                if backwards(from_year, to_year) {
                    return Ok(Added::Backwards);
                }
                if Employment::query().filter(Employment::user_id.eq(user)).count().await? >= MAX_ENTRIES {
                    return Ok(Added::Full);
                }
                let organization = organization.trim().to_owned();
                create!(Employment {
                    user_id: user,
                    organization_key: fold(&organization),
                    organization: organization,
                    title: filled(title),
                    from_year: from_year,
                    to_year: to_year,
                })
                .await?;
            }
            New::Language { code, native } => {
                if !LANGUAGES.contains(&code.as_str()) {
                    return Ok(Added::UnknownLanguage);
                }
                let mut row = UserLanguage::first_or_create(
                    UserLanguage::user_id.eq(user) & UserLanguage::code.eq(code.as_str()),
                    create!(UserLanguage {
                        user_id: user,
                        code: code.as_str(),
                    }),
                )
                .await?;
                update!(row { native: native }).await?;
            }
        }

        Ok(Added::Done)
    })
    .await
}

/// Removes one of the owner's entries; `false` if it is not theirs.
pub async fn remove(user: u64, kind: &str, id: u64) -> laravel::Result<bool> {
    let removed = match kind {
        "cities" => {
            Residence::query()
                .filter(Residence::id.eq(id) & Residence::user_id.eq(user))
                .delete()
                .await?
        }
        "studies" => {
            StudyPeriod::query()
                .filter(StudyPeriod::id.eq(id) & StudyPeriod::user_id.eq(user))
                .delete()
                .await?
        }
        "jobs" => {
            Employment::query()
                .filter(Employment::id.eq(id) & Employment::user_id.eq(user))
                .delete()
                .await?
        }
        "languages" => {
            UserLanguage::query()
                .filter(UserLanguage::id.eq(id) & UserLanguage::user_id.eq(user))
                .delete()
                .await?
        }
        _ => 0,
    };

    Ok(removed > 0)
}
