//! Where somebody lives, studied and worked, and the languages they speak.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::User;

#[model]
pub struct Residence {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub region_key: Option<String>,
    pub city: String,
    pub city_key: String,
    pub from_year: Option<i64>,
    /// Empty for where the person lives now.
    pub to_year: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct StudyPeriod {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// `school` or `university`.
    pub stage: String,
    pub institution: String,
    pub institution_key: String,
    pub faculty: Option<String>,
    pub faculty_key: Option<String>,
    pub from_year: Option<i64>,
    pub to_year: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Employment {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub organization: String,
    pub organization_key: String,
    pub title: Option<String>,
    pub from_year: Option<i64>,
    pub to_year: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct UserLanguage {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub code: String,
    #[default]
    pub native: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Residence)]
pub struct ResidenceFactory;

impl ResidenceFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Residence> {
        create!(Residence {
            user: User::factory(),
            city: "Vilnius",
            city_key: "vilnius",
        })
    }
}

#[factory(StudyPeriod)]
pub struct StudyPeriodFactory;

impl StudyPeriodFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<StudyPeriod> {
        create!(StudyPeriod {
            user: User::factory(),
            stage: "university",
            institution: "Vilnius University",
            institution_key: "vilnius university",
        })
    }
}

#[factory(Employment)]
pub struct EmploymentFactory;

impl EmploymentFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Employment> {
        create!(Employment {
            user: User::factory(),
            organization: "Harbour Studio",
            organization_key: "harbour studio",
        })
    }
}

#[factory(UserLanguage)]
pub struct UserLanguageFactory;

impl UserLanguageFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<UserLanguage> {
        create!(UserLanguage {
            user: User::factory(),
            code: "en",
        })
    }
}

/// Two people neither of whom is suggested to the other before `until`.
#[model]
pub struct SuggestionPause {
    pub id: u64,
    pub min_user_id: u64,
    #[belongs_to]
    pub min_user: BelongsTo<User>,
    pub max_user_id: u64,
    #[belongs_to]
    pub max_user: BelongsTo<User>,
    pub until: Date,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(SuggestionPause)]
pub struct SuggestionPauseFactory;

impl SuggestionPauseFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<SuggestionPause> {
        create!(SuggestionPause {
            min_user: User::factory(),
            max_user: User::factory(),
            until: laravel::now().in_tz("UTC").expect("UTC always exists").date(),
        })
    }
}
