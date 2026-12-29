//! How many people a rule reaches, and who gains access when rules change.

use std::collections::BTreeSet;

use laravel::db::col;

use super::profile::{ProfilePart, ProfileRules};
use super::{Relation, Rule, decide};
use crate::domain::{accounts, blocking};
use crate::models::{Audience, User};

/// A set of signed-in people, kept as who is left out or who is let in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Crowd {
    AllBut(BTreeSet<u64>),
    Only(BTreeSet<u64>),
}

impl Crowd {
    pub fn nobody() -> Self {
        Self::Only(BTreeSet::new())
    }

    /// The members `rule` lets in, apart from the owner.
    pub fn of(rule: &Rule) -> Self {
        // Friends and groups arrive with their modules: until then they hold nobody.
        if rule.limited || rule.group_id.is_some() {
            return Self::nobody();
        }
        let denied: BTreeSet<u64> = rule.deny_members.iter().copied().collect();
        match rule.audience {
            Some(Audience::Everyone | Audience::Members) => Self::AllBut(denied),
            Some(Audience::Custom) => Self::Only(
                rule.allow_members
                    .iter()
                    .copied()
                    .filter(|member| !denied.contains(member))
                    .collect(),
            ),
            Some(Audience::Friends | Audience::Close | Audience::OnlyMe) | None => Self::nobody(),
        }
    }

    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::AllBut(a), Self::AllBut(b)) => Self::AllBut(&a | &b),
            (Self::AllBut(out), Self::Only(people)) | (Self::Only(people), Self::AllBut(out)) => {
                Self::Only(&people - &out)
            }
            (Self::Only(a), Self::Only(b)) => Self::Only(&a & &b),
        }
    }

    /// Who is in `self` and was not in `before`.
    pub fn minus(self, before: Self) -> Self {
        match (self, before) {
            (Self::AllBut(out), Self::AllBut(was_out)) => Self::Only(&was_out - &out),
            (Self::AllBut(out), Self::Only(was_in)) => Self::AllBut(&out | &was_in),
            (Self::Only(people), Self::AllBut(was_out)) => Self::Only(&people & &was_out),
            (Self::Only(people), Self::Only(was_in)) => Self::Only(&people - &was_in),
        }
    }

    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::AllBut(a), Self::AllBut(b)) => Self::AllBut(&a & &b),
            (Self::AllBut(out), Self::Only(people)) | (Self::Only(people), Self::AllBut(out)) => {
                Self::AllBut(&out - &people)
            }
            (Self::Only(a), Self::Only(b)) => Self::Only(&a | &b),
        }
    }

    /// How many visible accounts other than the owner's are in it. Those the owner blocks are
    /// left out; those who block the owner are not, or a falling number would tell of it.
    async fn count(&self, owner: u64) -> laravel::Result<u64> {
        let others = User::query()
            .filter(User::id.ne(owner))
            .filter(accounts::visible())
            .filter(!col("users.id").is_in(blocking::blocked_ids(owner)));
        let others = match self {
            Self::AllBut(out) => others.filter(!User::id.is_in(out.iter().copied().collect::<Vec<_>>())),
            Self::Only(people) if people.is_empty() => return Ok(0),
            Self::Only(people) => others.filter(User::id.is_in(people.iter().copied().collect::<Vec<_>>())),
        };

        others.count().await
    }
}

fn members_of(rules: &ProfileRules, part: ProfilePart) -> Crowd {
    rules
        .chain(part)
        .map(Crowd::of)
        .fold(Crowd::AllBut(BTreeSet::new()), Crowd::and)
}

fn reaches_guests(rules: &ProfileRules, part: ProfilePart) -> bool {
    let guest = Relation::guest();
    rules.chain(part).all(|rule| decide(rule, &guest).allowed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    /// Signed-in people other than the owner.
    pub members: u64,
    pub signed_out: bool,
}

pub async fn reach(owner: u64, rules: &ProfileRules, part: ProfilePart) -> laravel::Result<Reach> {
    Ok(Reach {
        members: members_of(rules, part).count(owner).await?,
        signed_out: reaches_guests(rules, part),
    })
}

/// What a change would newly open: a difference of sets, not of counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Widening {
    pub parts: Vec<ProfilePart>,
    /// The other spellings of the name, which limited mode keeps back.
    pub spellings: bool,
    /// People who could not see at least one of these parts before.
    pub members: u64,
    pub signed_out: bool,
}

impl Widening {
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty() && !self.spellings
    }
}

/// `has_spellings` says whether the profile has other spellings of the name to open.
pub async fn widening(
    owner: u64,
    before: &ProfileRules,
    after: &ProfileRules,
    has_spellings: bool,
) -> laravel::Result<Widening> {
    let mut widening = Widening::default();
    let mut gained = Crowd::nobody();
    for part in ProfilePart::ALL {
        let added = members_of(after, part).minus(members_of(before, part));
        let signed_out = reaches_guests(after, part) && !reaches_guests(before, part);
        if signed_out || added.count(owner).await? > 0 {
            widening.parts.push(part);
        }
        widening.signed_out |= signed_out;
        gained = gained.or(added);
    }
    // They go with the card, to whoever may see it once limited mode is off.
    if has_spellings && before.is_limited() && !after.is_limited() {
        let added = members_of(after, ProfilePart::Card);
        let signed_out = reaches_guests(after, ProfilePart::Card);
        widening.spellings = signed_out || added.count(owner).await? > 0;
        widening.signed_out |= signed_out;
        gained = gained.or(added);
    }
    widening.members = gained.count(owner).await?;

    Ok(widening)
}
