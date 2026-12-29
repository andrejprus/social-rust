//! What other modules ask before they show or do something: defaults for new content,
//! forwarding, mentions, tags, lists and discovery. A missing setting means the safe default
//! and an unknown stored value means no.

use super::profile::may_see_card;
use super::{Decision, Relation, Rule, decide, decide_chain, relation};
use crate::domain::accounts;
use crate::domain::registration::normalize_email;
use crate::models::{Audience, AudienceListEntry, AudienceMemberEntry, AudienceRule, PrivacySetting, User};

pub const DEFAULT_POST: &str = "default_post";
pub const MENTION: &str = "mention";
pub const FRIEND_LIST: &str = "friend_list";
pub const FOLLOW_LIST: &str = "follow_list";

pub async fn settings(user: u64) -> laravel::Result<Option<PrivacySetting>> {
    PrivacySetting::first_where(PrivacySetting::user_id.eq(user)).await
}

async fn limited(user: u64) -> laravel::Result<bool> {
    Ok(settings(user).await?.is_some_and(|settings| settings.limited_mode))
}

/// The rule `owner` stored for a subject that is not an item of its own, else `default`.
/// Limited mode caps every one of them to friends.
pub async fn stored_rule(owner: u64, subject_type: &str, ability: &str, default: Audience) -> laravel::Result<Rule> {
    let row = AudienceRule::first_where(
        AudienceRule::user_id.eq(owner)
            & AudienceRule::subject_type.eq(subject_type)
            & AudienceRule::subject_id.eq(0)
            & AudienceRule::ability.eq(ability),
    )
    .await?;
    let mut rule = match row {
        Some(row) => Rule {
            group_id: Some(row.group_id).filter(|group| *group != 0),
            shareable: row.shareable,
            ..Rule::new(&row.audience)
        },
        None => Rule {
            audience: Some(default),
            ..Rule::default()
        },
    };
    let entries = AudienceMemberEntry::query()
        .filter(AudienceMemberEntry::user_id.eq(owner))
        .filter(AudienceMemberEntry::subject_type.eq(subject_type))
        .filter(AudienceMemberEntry::subject_id.eq(0))
        .get()
        .await?;
    for entry in entries.iter() {
        rule.add_exception(entry, ability);
    }
    let circles = AudienceListEntry::query()
        .filter(AudienceListEntry::user_id.eq(owner))
        .filter(AudienceListEntry::subject_type.eq(subject_type))
        .filter(AudienceListEntry::subject_id.eq(0))
        .get()
        .await?;
    for entry in circles.iter() {
        rule.add_list_exception(entry, ability);
    }
    rule.limited = limited(owner).await?;

    Ok(rule)
}

/// Who may read and who may comment on what `owner` publishes next. The publisher copies
/// both onto the item, so a later change of the default leaves old items as they are.
pub async fn new_post_rules(owner: u64) -> laravel::Result<(Rule, Rule)> {
    Ok((
        stored_rule(owner, DEFAULT_POST, "view", Audience::Friends).await?,
        stored_rule(owner, DEFAULT_POST, "comment", Audience::Friends).await?,
    ))
}

/// Commenting needs the right to read and the right to comment.
pub fn may_comment(view: &Rule, comment: &Rule, relation: &Relation) -> Decision {
    decide_chain([view, comment], relation)
}

/// Whether something under `rule` may be passed on to `target`: a repost, a share control, a
/// copied link or a preview for other sites. Unless it is marked shareable, it never goes to
/// everyone and never to a wider circle than it had.
pub fn may_share(rule: &Rule, target: Audience) -> bool {
    let Some(source) = rule.audience else {
        return false;
    };
    rule.shareable
        || match (source, target) {
            (_, Audience::Everyone) => false,
            (_, Audience::OnlyMe) | (Audience::Everyone | Audience::Members, _) => true,
            (Audience::Friends, Audience::Friends | Audience::Close) | (Audience::Close, Audience::Close) => true,
            _ => false,
        }
}

/// Whether `author` may mention `target`.
pub async fn may_mention(author: u64, target: &User) -> laravel::Result<bool> {
    if author == target.id {
        return Ok(true);
    }
    if !accounts::is_visible(target) {
        return Ok(false);
    }
    let rule = stored_rule(target.id, MENTION, "view", Audience::Friends).await?;

    Ok(decide(&rule, &relation(target.id, Some(author)).await?).allowed)
}

/// Where a new tag of somebody starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagStatus {
    Pending,
    Approved,
}

impl TagStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
        }
    }
}

pub async fn tag_status(tagged: u64) -> laravel::Result<TagStatus> {
    let review = settings(tagged).await?.is_none_or(|settings| settings.tag_review);

    Ok(if review {
        TagStatus::Pending
    } else {
        TagStatus::Approved
    })
}

/// Timelines show approved tags only, whatever else may be stored.
pub fn shows_on_timeline(stored_status: &str) -> bool {
    stored_status == TagStatus::Approved.as_str()
}

/// Only the tagged person removes their own tag.
pub fn may_remove_tag(actor: u64, tagged: u64) -> bool {
    actor == tagged
}

/// Nobody is ever found by a phone number.
pub const fn may_discover_by_phone() -> bool {
    false
}

/// The account behind an address for somebody searching: the exact address only, and only if
/// its owner chose to be found by it. Every other case gives the same empty answer. The route
/// that calls this must be throttled.
pub async fn find_by_email(asker: u64, address: &str) -> laravel::Result<Option<User>> {
    let Some(user) = User::first_where(User::email.eq(normalize_email(address))).await? else {
        return Ok(None);
    };
    let found = accounts::is_visible(&user)
        && settings(user.id)
            .await?
            .is_some_and(|settings| settings.discoverable_by_email)
        && !relation(user.id, Some(asker)).await?.blocked;

    Ok(found.then_some(user))
}

/// A list of people belongs to a profile: nobody sees it who may not see the card.
async fn may_see_list(owner: u64, viewer: Option<u64>, subject: &str, default: Audience) -> laravel::Result<bool> {
    if viewer == Some(owner) {
        return Ok(true);
    }
    let Some(user) = User::find(owner).await? else {
        return Ok(false);
    };
    if !may_see_card(&user, viewer).await? {
        return Ok(false);
    }
    let rule = stored_rule(owner, subject, "view", default).await?;

    Ok(decide(&rule, &relation(owner, viewer).await?).allowed)
}

/// Whether `viewer` may see whom `owner` follows.
pub async fn may_see_follow_list(owner: u64, viewer: Option<u64>) -> laravel::Result<bool> {
    may_see_list(owner, viewer, FOLLOW_LIST, Audience::OnlyMe).await
}

/// Whether `viewer` may see the friend list of `owner` at all.
pub async fn may_see_friend_list(owner: u64, viewer: Option<u64>) -> laravel::Result<bool> {
    may_see_list(owner, viewer, FRIEND_LIST, Audience::Friends).await
}

/// Whether a permitted visitor of the friend list gets only the friends they share with the
/// owner. The list must be narrowed before it is counted or paginated.
pub async fn friend_list_mutual_only(owner: u64) -> laravel::Result<bool> {
    Ok(settings(owner)
        .await?
        .is_none_or(|settings| settings.friend_list_mutual_only))
}
