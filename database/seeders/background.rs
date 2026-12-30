//! Where the demo accounts live, studied and worked, so that people search and suggestions
//! have something to show: shared cities, schools and workplaces, open and closed details.

use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::domain::background::{self, New};
use crate::domain::discovery::words::fold;
use crate::domain::friends::{self, requests};
use crate::models::{Audience, Employment, Profile, Residence, StudyPeriod, SuggestionPause, User, UserLanguage};

use super::Demo;

use Audience::{Everyone, Friends, Members, OnlyMe};

struct Life {
    city: (&'static str, &'static str, &'static str),
    /// Where they lived before, and until when.
    before: (&'static str, i64),
    school: &'static str,
    university: (&'static str, &'static str),
    job: (&'static str, &'static str),
    former: &'static str,
    profession: &'static str,
    native: &'static str,
    other: &'static str,
    /// City, study, work, profession, languages and interests.
    audiences: [Audience; 6],
}

macro_rules! life {
    ($city:literal, $region:literal, $country:literal, before $old:literal to $left:literal,
     school $school:literal, $university:literal in $faculty:literal,
     $title:literal at $employer:literal, was $former:literal, $profession:literal,
     speaks $native:literal and $other:literal, $audiences:expr) => {
        Life {
            city: ($city, $region, $country),
            before: ($old, $left),
            school: $school,
            university: ($university, $faculty),
            job: ($title, $employer),
            former: $former,
            profession: $profession,
            native: $native,
            other: $other,
            audiences: $audiences,
        }
    };
}

#[rustfmt::skip]
const LIVES: [Life; 10] = [
    life!("Vilnius", "Vilnius County", "Lithuania", before "Klaipėda" to 2016, school "Old Town Gymnasium",
        "Vilnius University" in "Faculty of Communication", "Photographer" at "Harbour Studio",
        was "Northern Prints", "Photographer", speaks "en" and "lt",
        [Members, Members, Members, Members, Members, Members]),
    life!("Vilnius", "Vilnius County", "Lithuania", before "Kaunas" to 2018, school "Old Town Gymnasium",
        "Kaunas University of Technology" in "Faculty of Chemical Technology", "Baker" at "Crumb and Crust",
        was "Harbour Studio", "Baker", speaks "en" and "pl",
        [Members, Friends, Members, Members, Members, Members]),
    life!("Kaunas", "Kaunas County", "Lithuania", before "Vilnius" to 2020, school "Riverside School",
        "Vilnius University" in "Faculty of History", "Archivist" at "City Library",
        was "Northern Prints", "Librarian", speaks "lt" and "en",
        [Everyone, Members, Members, Members, Everyone, Members]),
    life!("Vilnius", "Vilnius County", "Lithuania", before "Riga" to 2014, school "Hill School",
        "University of Latvia" in "Faculty of Geography", "Mountain guide" at "Ridge Walks",
        was "Harbour Studio", "Guide", speaks "lv" and "en",
        [Members, Members, Friends, Members, Members, Friends]),
    life!("Riga", "Riga Region", "Latvia", before "Tallinn" to 2019, school "Hill School",
        "University of Tartu" in "Faculty of Arts", "Illustrator" at "Heron Books",
        was "City Library", "Illustrator", speaks "et" and "en",
        [Members, Members, Members, Members, Members, Members]),
    life!("Tallinn", "Harju County", "Estonia", before "Tartu" to 2012, school "Riverside School",
        "University of Tartu" in "Faculty of History", "Teacher" at "Riverside School",
        was "City Library", "Teacher", speaks "et" and "ru",
        [Members, OnlyMe, Members, Members, OnlyMe, Members]),
    life!("Kaunas", "Kaunas County", "Lithuania", before "Warsaw" to 2015, school "Old Town Gymnasium",
        "Kaunas University of Technology" in "Faculty of Informatics", "Nurse" at "Central Hospital",
        was "Field Clinic", "Nurse", speaks "pl" and "lt",
        [Members, Members, Members, OnlyMe, Members, OnlyMe]),
    life!("Vilnius", "Vilnius County", "Lithuania", before "Berlin" to 2021, school "Hill School",
        "Vilnius University" in "Faculty of Communication", "Sound engineer" at "Loud Room",
        was "Harbour Studio", "Musician", speaks "de" and "en",
        [Friends, Members, Members, Members, Members, Members]),
    life!("Klaipėda", "Klaipėda County", "Lithuania", before "London" to 2010, school "Harbour School",
        "University of Southampton" in "Faculty of Engineering", "Sailing instructor" at "Baltic Sailing Club",
        was "Northern Airways", "Pilot", speaks "en" and "fr",
        [Members, Members, Members, Members, Members, Members]),
    life!("Vilnius", "Vilnius County", "Lithuania", before "Lviv" to 2022, school "Riverside School",
        "Vilnius University" in "Faculty of History", "Translator" at "Heron Books",
        was "Crumb and Crust", "Translator", speaks "uk" and "en",
        [Members, Members, Members, Members, Members, Members]),
];

/// Running it again keeps what is there and fills only what is missing.
pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    for (number, life) in (1..=demos.len()).zip(&LIVES) {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            continue;
        };
        fill(user.id, life).await?;
    }
    pause().await?;

    Ok(())
}

/// The region and country of a city somebody lived in before.
fn place(city: &str) -> (&'static str, &'static str) {
    match city {
        "Kaunas" => ("Kaunas County", "Lithuania"),
        "Vilnius" => ("Vilnius County", "Lithuania"),
        "Riga" => ("Riga Region", "Latvia"),
        "Tallinn" => ("Harju County", "Estonia"),
        "Tartu" => ("Tartu County", "Estonia"),
        "Warsaw" => ("Masovian Voivodeship", "Poland"),
        "Berlin" => ("Berlin", "Germany"),
        "London" => ("Greater London", "United Kingdom"),
        "Lviv" => ("Lviv Oblast", "Ukraine"),
        _ => ("Klaipėda County", "Lithuania"),
    }
}

async fn fill(user: u64, life: &Life) -> laravel::Result<()> {
    let (city, region, country) = life.city;
    let (old, left) = life.before;
    if Residence::first_where(Residence::user_id.eq(user)).await?.is_none() {
        for (city, region, country, from_year, to_year) in [
            (city, Some(region), Some(country), Some(left), None),
            (old, Some(place(old).0), Some(place(old).1), Some(left - 6), Some(left)),
        ] {
            let entry = New::City {
                city: city.to_owned(),
                region: region.map(str::to_owned),
                country: country.map(str::to_owned),
                from_year,
                to_year,
            };
            background::add(user, entry).await?;
        }
    }
    if StudyPeriod::first_where(StudyPeriod::user_id.eq(user)).await?.is_none() {
        let (university, faculty) = life.university;
        for (stage, institution, faculty, from_year, to_year) in [
            ("school", life.school, None, 2001, 2012),
            ("university", university, Some(faculty), 2012, 2016),
        ] {
            let entry = New::Study {
                stage: stage.to_owned(),
                institution: institution.to_owned(),
                faculty: faculty.map(str::to_owned),
                from_year: Some(from_year),
                to_year: Some(to_year),
            };
            background::add(user, entry).await?;
        }
    }
    if Employment::first_where(Employment::user_id.eq(user)).await?.is_none() {
        let (title, employer) = life.job;
        for (organization, title, from_year, to_year) in [
            (employer, title, 2020, None),
            (life.former, "Assistant", 2016, Some(2020)),
        ] {
            let entry = New::Job {
                organization: organization.to_owned(),
                title: Some(title.to_owned()),
                from_year: Some(from_year),
                to_year,
            };
            background::add(user, entry).await?;
        }
    }
    if UserLanguage::first_where(UserLanguage::user_id.eq(user))
        .await?
        .is_none()
    {
        for (code, native) in [(life.native, true), (life.other, false)] {
            let entry = New::Language {
                code: code.to_owned(),
                native,
            };
            background::add(user, entry).await?;
        }
    }
    if let Some(mut profile) = Profile::first_where(Profile::user_id.eq(user)).await?
        && profile.profession.is_none()
    {
        let [city, study, work, profession, spoken, liked] = life.audiences.map(Audience::as_str);
        update!(profile {
            city_audience: city,
            education_audience: study,
            work_audience: work,
            profession_audience: profession,
            languages_audience: spoken,
            interests_audience: liked,
            profession: Some(life.profession.to_owned()),
            profession_key: Some(fold(life.profession)),
            suggest_by_profession: life.profession != "Nurse",
        })
        .await?;
    }

    Ok(())
}

/// One pair that stays out of each other's suggestions, so that the table is not empty.
async fn pause() -> laravel::Result<()> {
    let first = User::first_where(User::email.eq("user2@example.com")).await?;
    let second = User::first_where(User::email.eq("user7@example.com")).await?;
    let (Some(first), Some(second)) = (first, second) else {
        return Ok(());
    };
    let (min, max) = friends::pair(first.id, second.id);
    let until = requests::today()
        .checked_add(1_i64.year())
        .unwrap_or_else(|_| requests::today());
    SuggestionPause::first_or_create(
        SuggestionPause::min_user_id.eq(min) & SuggestionPause::max_user_id.eq(max),
        create!(SuggestionPause {
            min_user_id: min,
            max_user_id: max,
            until: until,
        }),
    )
    .await?;

    Ok(())
}
