//! The rules of a profile: who sees the card, and each part on it.

use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Decision, Relation, Rule, decide_chain, relation};
use crate::domain::{accounts, blocking};
use crate::models::{AudienceMemberEntry, PrivacySetting, Profile, User};

/// What a person can give an audience to on their profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProfilePart {
    Card,
    Bio,
    BirthDate,
    Gender,
    City,
    Education,
    Work,
    Profession,
    Languages,
    Interests,
}

impl ProfilePart {
    /// In the order the variants are declared, which the rules are kept in.
    pub const ALL: [Self; 10] = [
        Self::Card,
        Self::Bio,
        Self::BirthDate,
        Self::Gender,
        Self::City,
        Self::Education,
        Self::Work,
        Self::Profession,
        Self::Languages,
        Self::Interests,
    ];
    /// The parts the profile form and the questionnaire choose.
    pub const BASIC: [Self; 4] = [Self::Card, Self::Bio, Self::BirthDate, Self::Gender];
    /// The parts chosen beside their entries.
    pub const DETAILS: [Self; 6] = [
        Self::City,
        Self::Education,
        Self::Work,
        Self::Profession,
        Self::Languages,
        Self::Interests,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Bio => "bio",
            Self::BirthDate => "birth_date",
            Self::Gender => "gender",
            Self::City => "city",
            Self::Education => "education",
            Self::Work => "work",
            Self::Profession => "profession",
            Self::Languages => "languages",
            Self::Interests => "interests",
        }
    }

    pub fn subject_type(self) -> &'static str {
        match self {
            Self::Card => "profile_card",
            Self::Bio => "profile_bio",
            Self::BirthDate => "profile_birth_date",
            Self::Gender => "profile_gender",
            Self::City => "profile_city",
            Self::Education => "profile_education",
            Self::Work => "profile_work",
            Self::Profession => "profile_profession",
            Self::Languages => "profile_languages",
            Self::Interests => "profile_interests",
        }
    }

    /// The column of `profiles` holding its audience.
    pub fn column(self) -> &'static str {
        match self {
            Self::Card => "profiles.card_audience",
            Self::Bio => "profiles.bio_audience",
            Self::BirthDate => "profiles.birth_date_audience",
            Self::Gender => "profiles.gender_audience",
            Self::City => "profiles.city_audience",
            Self::Education => "profiles.education_audience",
            Self::Work => "profiles.work_audience",
            Self::Profession => "profiles.profession_audience",
            Self::Languages => "profiles.languages_audience",
            Self::Interests => "profiles.interests_audience",
        }
    }

    pub fn of_subject(subject_type: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.subject_type() == subject_type)
    }

    /// The translation key of its name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Card => "audience.card",
            Self::Bio => "field.bio",
            Self::BirthDate => "field.birth_date",
            Self::Gender => "field.gender",
            Self::City => "background.city",
            Self::Education => "background.education",
            Self::Work => "background.work",
            Self::Profession => "background.profession",
            Self::Languages => "background.languages",
            Self::Interests => "background.interests",
        }
    }
}

/// What applies to a profile besides its four stored audiences.
#[derive(Clone, Debug, Default)]
pub struct Exceptions {
    pub entries: Vec<AudienceMemberEntry>,
    pub limited: bool,
}

impl Exceptions {
    pub async fn of(owner: u64) -> laravel::Result<Self> {
        let entries = AudienceMemberEntry::query()
            .filter(AudienceMemberEntry::user_id.eq(owner))
            .filter(AudienceMemberEntry::subject_type.is_in(ProfilePart::ALL.map(ProfilePart::subject_type)))
            .filter(AudienceMemberEntry::subject_id.eq(0))
            .order_by(AudienceMemberEntry::id)
            .get()
            .await?
            .into_iter()
            .collect();
        let limited = PrivacySetting::first_where(PrivacySetting::user_id.eq(owner))
            .await?
            .is_some_and(|settings| settings.limited_mode);

        Ok(Self { entries, limited })
    }
}

/// The rules of one profile, in the order of `ProfilePart::ALL`.
#[derive(Clone, Debug)]
pub struct ProfileRules {
    rules: [Rule; 10],
    limited: bool,
}

impl ProfileRules {
    /// The rules as the stored audiences alone give them, in the order of `ProfilePart::ALL`.
    /// Parts left off the end are closed.
    pub fn new<const N: usize>(stored: [&str; N]) -> Self {
        Self {
            rules: std::array::from_fn(|at| Rule::new(stored.get(at).copied().unwrap_or("only_me"))),
            limited: false,
        }
    }

    pub fn except(mut self, exceptions: &Exceptions) -> Self {
        self.limited = exceptions.limited;
        for (part, rule) in ProfilePart::ALL.into_iter().zip(&mut self.rules) {
            rule.limited = exceptions.limited && part != ProfilePart::Card;
            for entry in exceptions
                .entries
                .iter()
                .filter(|entry| entry.subject_type == part.subject_type())
            {
                rule.add_exception(entry, "view");
            }
        }
        self
    }

    pub async fn of(profile: &Profile) -> laravel::Result<Self> {
        let exceptions = Exceptions::of(profile.user_id).await?;

        Ok(Self::new(stored(profile)).except(&exceptions))
    }

    /// What must allow a part: the card first, since nothing shows without it.
    pub fn chain(&self, part: ProfilePart) -> impl Iterator<Item = &Rule> {
        let [card, ..] = &self.rules;
        let own = (part != ProfilePart::Card).then(|| &self.rules[part as usize]);

        std::iter::once(card).chain(own)
    }

    pub fn decide(&self, part: ProfilePart, relation: &Relation) -> Decision {
        decide_chain(self.chain(part), relation)
    }

    /// Whether the owner is in limited mode.
    pub fn is_limited(&self) -> bool {
        self.limited
    }

    /// Whether limited mode keeps this visitor to name, handle and photo.
    pub fn limits(&self, relation: &Relation) -> bool {
        self.limited && !relation.is_owner && !relation.friend
    }
}

pub fn stored(profile: &Profile) -> [&str; 10] {
    [
        &profile.card_audience,
        &profile.bio_audience,
        &profile.birth_date_audience,
        &profile.gender_audience,
        &profile.city_audience,
        &profile.education_audience,
        &profile.work_audience,
        &profile.profession_audience,
        &profile.languages_audience,
        &profile.interests_audience,
    ]
}

/// `may_see_card` as `owner` may learn it: a block `viewer` set against them does not show.
pub async fn may_see_card_as_told(owner: &User, viewer: u64) -> laravel::Result<bool> {
    if viewer == owner.id {
        return Ok(true);
    }
    if !accounts::is_visible(owner) {
        return Ok(false);
    }
    let Some(profile) = Profile::first_where(Profile::user_id.eq(owner.id)).await? else {
        return Ok(false);
    };
    let mut relation = relation(owner.id, Some(viewer)).await?;
    if relation.blocked && blocking::blocked_by(owner.id, viewer).await?.is_none() {
        relation.blocked = false;
    }

    Ok(ProfileRules::of(&profile)
        .await?
        .decide(ProfilePart::Card, &relation)
        .allowed)
}

/// Whether `visitor` may see the card of `owner`, and with it the photo. The owner is let in
/// first, since a photo can be uploaded before there is a profile.
pub async fn may_see_card(owner: &User, visitor: Option<u64>) -> laravel::Result<bool> {
    if visitor == Some(owner.id) {
        return Ok(true);
    }
    if !accounts::is_visible(owner) {
        return Ok(false);
    }
    let Some(profile) = Profile::first_where(Profile::user_id.eq(owner.id)).await? else {
        return Ok(false);
    };
    let relation = relation(owner.id, visitor).await?;

    Ok(ProfileRules::of(&profile)
        .await?
        .decide(ProfilePart::Card, &relation)
        .allowed)
}
