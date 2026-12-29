//! How many people a rule reaches, and who gains access when rules change.

use std::collections::{BTreeMap, BTreeSet};

use laravel::db::{self, col};

use super::profile::{ProfilePart, ProfileRules};
use super::{Relation, Rule, decide};
use crate::domain::{accounts, blocking, circles, friends};
use crate::models::{Audience, CircleMember, User};

/// Whom the owner counts as what.
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub friends: BTreeSet<u64>,
    pub close: BTreeSet<u64>,
    /// The members of each of the owner's circles.
    pub circles: BTreeMap<u64, BTreeSet<u64>>,
    /// Those in a restricted circle.
    pub restricted: BTreeSet<u64>,
}

impl Known {
    pub async fn of(owner: u64) -> laravel::Result<Self> {
        // Members of a restricted circle count as no friends at all.
        let restricted = circles::restricted_members(owner).await?;
        let friends = User::query()
            .filter(friends::ids_condition("users.id", owner))
            .get()
            .await?
            .iter()
            .map(|user| user.id)
            .filter(|id| !restricted.contains(id))
            .collect();
        let close = friends::close_ids(owner)
            .await?
            .into_iter()
            .filter(|id| !restricted.contains(id))
            .collect();

        let mut members = BTreeMap::new();
        for circle in circles::of(owner).await? {
            let rows = CircleMember::query()
                .filter(CircleMember::circle_id.eq(circle.id))
                .get()
                .await?;
            members.insert(circle.id, rows.iter().map(|row| row.member_id).collect());
        }

        Ok(Self {
            friends,
            close,
            circles: members,
            restricted: restricted.into_iter().collect(),
        })
    }

    /// Everybody on any of these circles.
    fn on(&self, lists: &[u64]) -> impl Iterator<Item = u64> {
        lists
            .iter()
            .filter_map(|list| self.circles.get(list))
            .flatten()
            .copied()
    }
}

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
    pub fn of(rule: &Rule, known: &Known) -> Self {
        // Groups arrive with their module: until then they hold nobody.
        if rule.group_id.is_some() {
            return Self::nobody();
        }
        let denied: BTreeSet<u64> = rule
            .deny_members
            .iter()
            .copied()
            .chain(known.on(&rule.deny_lists))
            .collect();
        let only = |people: &BTreeSet<u64>| Self::Only(people - &denied);
        let crowd = match rule.audience {
            Some(Audience::Everyone | Audience::Members) => Self::AllBut(denied.clone()),
            Some(Audience::Friends) => only(&known.friends),
            Some(Audience::Close) => only(&known.close),
            Some(Audience::Custom) => {
                let named: BTreeSet<u64> = rule
                    .allow_members
                    .iter()
                    .copied()
                    .chain(known.on(&rule.allow_lists))
                    .collect();
                only(&(&named - &known.restricted))
            }
            Some(Audience::OnlyMe) | None => Self::nobody(),
        };
        // Limited mode leaves the friends of whoever the audience lets in.
        if rule.limited {
            crowd.and(Self::Only(known.friends.clone()))
        } else {
            crowd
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

    /// How many visible accounts other than the owner's are in it.
    pub(crate) async fn count(&self, owner: u64) -> laravel::Result<u64> {
        self.counted(owner, User::query()).await
    }

    /// The same without those the owner blocks, for the numbers shown beside an audience.
    /// Those who block the owner stay in, or a falling number would tell of it.
    pub(crate) async fn count_reached(&self, owner: u64) -> laravel::Result<u64> {
        let others = User::query().filter(!col("users.id").is_in(blocking::blocked_ids(owner)));

        self.counted(owner, others).await
    }

    async fn counted(&self, owner: u64, others: db::Builder<User>) -> laravel::Result<u64> {
        let others = others.filter(User::id.ne(owner)).filter(accounts::visible());
        let others = match self {
            Self::AllBut(out) => others.filter(!User::id.is_in(out.iter().copied().collect::<Vec<_>>())),
            Self::Only(people) if people.is_empty() => return Ok(0),
            Self::Only(people) => others.filter(User::id.is_in(people.iter().copied().collect::<Vec<_>>())),
        };

        others.count().await
    }
}

fn members_of(rules: &ProfileRules, part: ProfilePart, known: &Known) -> Crowd {
    rules
        .chain(part)
        .map(|rule| Crowd::of(rule, known))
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
        members: members_of(rules, part, &Known::of(owner).await?)
            .count_reached(owner)
            .await?,
        signed_out: reaches_guests(rules, part),
    })
}

/// What a change would newly open: a difference of sets, not of counts. People the owner
/// blocks count too: a block can end, and what was opened meanwhile stays open.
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
    let known = Known::of(owner).await?;
    for part in ProfilePart::ALL {
        let added = members_of(after, part, &known).minus(members_of(before, part, &known));
        let signed_out = reaches_guests(after, part) && !reaches_guests(before, part);
        if signed_out || added.count(owner).await? > 0 {
            widening.parts.push(part);
        }
        widening.signed_out |= signed_out;
        gained = gained.or(added);
    }
    // They go with the card, to whoever may see it once limited mode is off.
    if has_spellings && before.is_limited() && !after.is_limited() {
        let added = members_of(after, ProfilePart::Card, &known);
        let signed_out = reaches_guests(after, ProfilePart::Card);
        widening.spellings = signed_out || added.count(owner).await? > 0;
        widening.signed_out |= signed_out;
        gained = gained.or(added);
    }
    widening.members = gained.count(owner).await?;

    Ok(widening)
}
