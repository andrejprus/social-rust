//! Who may see or do what. This is the only access rule of the portal: every module that
//! shows something of one person to another asks here.
//!
//! The order is fixed and the first match wins. The owner is always let in; then everything
//! that refuses (a block, anything unknown, an exclusion, a left group, limited mode); only
//! then the audience lets somebody in. So a refusal beats a permission wherever they overlap.

pub mod center;
pub mod lists;
pub mod policy;
pub mod profile;
pub mod reach;
pub mod scope;

use serde::Serialize;

use crate::domain::{blocking, circles, friends};
use crate::models::{Audience, AudienceListEntry, AudienceMemberEntry, User};

/// How one visitor stands to the owner. Groups arrive with their module; until then there are
/// none.
#[derive(Clone, Debug, Default)]
pub struct Relation {
    /// `None` is a signed-out visitor.
    pub viewer: Option<u64>,
    pub is_owner: bool,
    /// Signed in, but the address is not confirmed: what is for members is not yet for them.
    pub unconfirmed: bool,
    /// Blocked in either direction.
    pub blocked: bool,
    /// A confirmed two-way friendship.
    pub friend: bool,
    /// A friend the owner has pinned as a close one.
    pub close: bool,
    /// The owner's circles the visitor is in.
    pub lists: Vec<u64>,
    /// One of those circles is a restricted one: the visitor sees only what is open to all.
    pub restricted: bool,
    /// The groups the visitor belongs to now.
    pub groups: Vec<u64>,
}

impl Relation {
    pub fn guest() -> Self {
        Self::default()
    }

    /// A signed-in person who is in no way special; what a preview "for members" shows.
    pub fn any_member() -> Self {
        Self {
            // No account has this id, so no exclusion names it.
            viewer: Some(0),
            ..Self::default()
        }
    }

    /// What a preview "for friends" shows.
    pub fn any_friend() -> Self {
        Self {
            friend: true,
            ..Self::any_member()
        }
    }

    pub fn between(owner: u64, viewer: Option<u64>) -> Self {
        Self {
            viewer,
            is_owner: viewer == Some(owner),
            ..Self::default()
        }
    }
}

/// How `viewer` stands to `owner` right now. Read on every request and never cached, so a
/// block, a lost friendship, a changed circle or a left group counts at once. Groups are
/// filled in here when their module exists.
pub async fn relation(owner: u64, viewer: Option<u64>) -> laravel::Result<Relation> {
    let mut relation = Relation::between(owner, viewer);
    if let Some(viewer) = viewer.filter(|viewer| *viewer != owner) {
        relation.unconfirmed = !User::query()
            .filter(User::id.eq(viewer) & User::email_verified_at.is_not_null())
            .exists()
            .await?;
        relation.blocked = blocking::between(owner, viewer).await?;
        for circle in circles::containing(owner, viewer).await? {
            relation.lists.push(circle.id);
            relation.restricted |= circle.restricted;
        }
        relation.friend = !relation.blocked && !relation.restricted && friends::are_friends(owner, viewer).await?;
        // A pin left behind by an ended friendship grants nothing.
        relation.close = relation.friend && friends::is_close(owner, viewer).await?;
    }

    Ok(relation)
}

/// The rule of one subject, with its exceptions.
#[derive(Clone, Debug, Default)]
pub struct Rule {
    /// `None` is a stored value this version does not know.
    pub audience: Option<Audience>,
    pub allow_members: Vec<u64>,
    pub deny_members: Vec<u64>,
    pub allow_lists: Vec<u64>,
    pub deny_lists: Vec<u64>,
    /// Limited to the current members of this group.
    pub group_id: Option<u64>,
    /// Whether it may be passed on to a public place.
    pub shareable: bool,
    /// The owner is in limited mode and this is more than name, handle and photo.
    pub limited: bool,
}

impl Rule {
    pub fn new(stored: &str) -> Self {
        Self {
            audience: Audience::parse(stored),
            ..Self::default()
        }
    }

    /// Takes in one exception as far as it concerns `ability` (`view` or `comment`). Anything
    /// that is not a plain permission keeps the person out.
    pub fn add_exception(&mut self, entry: &AudienceMemberEntry, ability: &str) {
        let other = if ability == "view" { "comment" } else { "view" };
        if entry.ability == other {
            return;
        }
        if entry.ability == ability && entry.effect == "allow" {
            self.allow_members.push(entry.member_id);
        } else {
            self.deny_members.push(entry.member_id);
        }
    }

    /// The same for a circle.
    pub fn add_list_exception(&mut self, entry: &AudienceListEntry, ability: &str) {
        let other = if ability == "view" { "comment" } else { "view" };
        if entry.ability == other {
            return;
        }
        if entry.ability == ability && entry.effect == "allow" {
            self.allow_lists.push(entry.list_id);
        } else {
            self.deny_lists.push(entry.list_id);
        }
    }

    fn has_exclusions(&self) -> bool {
        !self.deny_members.is_empty() || !self.deny_lists.is_empty()
    }
}

/// Why somebody is let in or not. Told to the owner only, never to the visitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Owner,
    Public,
    SignedIn,
    Friend,
    CloseFriend,
    Listed,
    Blocked,
    UnknownPolicy,
    Excluded,
    GuestWithExclusions,
    LeftGroup,
    LimitedMode,
    /// In a restricted circle of the owner.
    Restricted,
    OnlyMe,
    NotSignedIn,
    NotFriend,
    NotCloseFriend,
    NotListed,
    /// What it was taken from does not allow it.
    SourceDenies,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Decision {
    pub allowed: bool,
    pub reason: Reason,
}

const fn allow(reason: Reason) -> Decision {
    Decision { allowed: true, reason }
}

const fn deny(reason: Reason) -> Decision {
    Decision { allowed: false, reason }
}

pub fn decide(rule: &Rule, relation: &Relation) -> Decision {
    if relation.is_owner {
        return allow(Reason::Owner);
    }
    if relation.blocked {
        return deny(Reason::Blocked);
    }
    let Some(audience) = rule.audience else {
        return deny(Reason::UnknownPolicy);
    };
    let listed = |lists: &[u64]| lists.iter().any(|list| relation.lists.contains(list));
    let named = |members: &[u64]| relation.viewer.is_some_and(|viewer| members.contains(&viewer));

    if named(&rule.deny_members) || listed(&rule.deny_lists) {
        return deny(Reason::Excluded);
    }
    // Otherwise an excluded person would only have to sign out.
    if rule.has_exclusions() && relation.viewer.is_none() {
        return deny(Reason::GuestWithExclusions);
    }
    if rule.group_id.is_some_and(|group| !relation.groups.contains(&group)) {
        return deny(Reason::LeftGroup);
    }
    if rule.limited && !relation.friend {
        return deny(Reason::LimitedMode);
    }
    if relation.restricted && matches!(audience, Audience::Friends | Audience::Close | Audience::Custom) {
        return deny(Reason::Restricted);
    }

    match audience {
        Audience::Everyone => allow(Reason::Public),
        Audience::Members if relation.viewer.is_some() && !relation.unconfirmed => allow(Reason::SignedIn),
        Audience::Friends if relation.friend => allow(Reason::Friend),
        Audience::Close if relation.close => allow(Reason::CloseFriend),
        Audience::Custom if named(&rule.allow_members) || listed(&rule.allow_lists) => allow(Reason::Listed),
        Audience::Members => deny(Reason::NotSignedIn),
        Audience::Friends => deny(Reason::NotFriend),
        Audience::Close => deny(Reason::NotCloseFriend),
        Audience::Custom => deny(Reason::NotListed),
        Audience::OnlyMe => deny(Reason::OnlyMe),
    }
}

/// Allowed only if every rule of one owner allows: a part of a profile and its card. The
/// reason is the first refusal, else that of the narrowest permission.
pub fn decide_chain<'a>(rules: impl IntoIterator<Item = &'a Rule>, relation: &Relation) -> Decision {
    let narrowness = |reason| match reason {
        Reason::Public => 0,
        Reason::SignedIn => 1,
        _ => 2,
    };
    let mut narrowest: Option<Decision> = None;
    for rule in rules {
        let decision = decide(rule, relation);
        if !decision.allowed {
            return decision;
        }
        if narrowest.is_none_or(|kept| narrowness(decision.reason) > narrowness(kept.reason)) {
            narrowest = Some(decision);
        }
    }

    // Nothing to ask means nothing allows it.
    narrowest.unwrap_or(deny(Reason::UnknownPolicy))
}

/// A repost and what it was taken from, each with its own rule and how the visitor stands
/// to its own owner. Sources are asked as they are now, never as they were when reposted,
/// so a source that was narrowed or deleted stops being shown.
pub fn decide_repost(item: (&Rule, &Relation), sources: &[Option<(&Rule, &Relation)>]) -> Decision {
    let own = decide(item.0, item.1);
    if !own.allowed {
        return own;
    }
    let refused = sources
        .iter()
        .any(|source| source.is_none_or(|(rule, relation)| !decide(rule, relation).allowed));

    if refused { deny(Reason::SourceDenies) } else { own }
}
