//! The privacy screen: what the owner reads there and the changes made from it. Anything that
//! would show more than before needs the owner's explicit agreement.

use laravel::db;
use laravel::lang;
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::Enum;
use serde::{Deserialize, Serialize};

use super::profile::{Exceptions, ProfilePart, ProfileRules, stored};
use super::reach::{self, Reach, Widening};
use super::{Reason, lists, policy, relation};
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, blocking, circles, profiles};
use crate::models::{Audience, AudienceMemberEntry, AudienceRule, OfferedAudience, PrivacySetting, Profile, User};

const PER_PAGE: u64 = 20;

/// Spells out who would newly see what, for the confirmation before it happens.
pub fn describe(widening: &Widening) -> String {
    let mut parts: Vec<String> = widening.parts.iter().map(|part| lang::get!(part.label())).collect();
    if widening.spellings {
        parts.push(lang::get!("privacy.widening_spellings"));
    }
    let parts = parts.join(", ");
    let members = match widening.members {
        1 => lang::get!("privacy.widening_member", parts = parts),
        count => lang::get!("privacy.widening_members", parts = parts, count = count),
    };

    match (widening.members, widening.signed_out) {
        (0, true) => lang::get!("privacy.widening_signed_out_only", parts = parts),
        (_, true) => format!("{members} {}", lang::get!("privacy.widening_signed_out")),
        (_, false) => members,
    }
}

/// One part of the profile as the screen lists it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleRow {
    pub part: &'static str,
    pub audience: OfferedAudience,
    pub excluded: usize,
    pub reach: Reach,
}

pub async fn rules(owner: u64, profile: &Profile) -> laravel::Result<Vec<RuleRow>> {
    let exceptions = Exceptions::of(owner).await?;
    let rules = ProfileRules::new(stored(profile)).except(&exceptions);
    let mut rows = Vec::new();
    for (part, audience) in ProfilePart::ALL.into_iter().zip(stored(profile)) {
        rows.push(RuleRow {
            part: part.key(),
            audience: OfferedAudience::shown(audience),
            excluded: rules.chain(part).last().map_or(0, |rule| rule.deny_members.len()),
            reach: reach::reach(owner, &rules, part).await?,
        });
    }

    Ok(rows)
}

/// How many people each part would reach with these audiences, before they are saved.
pub async fn reach_of(owner: u64, audiences: [&str; 4]) -> laravel::Result<Vec<(ProfilePart, Reach)>> {
    let rules = ProfileRules::new(audiences).except(&Exceptions::of(owner).await?);
    let mut all = Vec::new();
    for part in ProfilePart::BASIC {
        all.push((part, reach::reach(owner, &rules, part).await?));
    }

    Ok(all)
}

/// Somebody the owner may currently see.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
}

/// One person kept out of one part. `person` is absent once they are hidden from the owner,
/// who can still remove the entry.
#[derive(Debug, Serialize)]
pub struct ExceptionRow {
    pub id: u64,
    pub part: &'static str,
    pub person: Option<Person>,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub items: Vec<ExceptionRow>,
    pub total: u64,
    pub previous: Option<String>,
    pub next: Option<String>,
}

async fn visible_person(member: u64, owner: u64) -> laravel::Result<Option<Person>> {
    let (Some(user), Some(profile)) = (User::find(member).await?, profiles::find(member).await?) else {
        return Ok(None);
    };

    Ok(profiles::card_for(&user, &profile, Some(owner))
        .await?
        .map(|card| Person {
            name: card.name,
            handle: card.handle,
            avatar_url: card.avatar_url,
        }))
}

/// Who the owner keeps out of the given parts, a page at a time.
pub async fn exceptions(owner: u64, parts: &[ProfilePart]) -> laravel::Result<Page> {
    let subjects: Vec<&str> = parts.iter().copied().map(ProfilePart::subject_type).collect();
    let entries: Paginator<AudienceMemberEntry> = AudienceMemberEntry::query()
        .filter(AudienceMemberEntry::user_id.eq(owner))
        .filter(AudienceMemberEntry::subject_type.is_in(subjects))
        .filter(AudienceMemberEntry::subject_id.eq(0))
        .filter(AudienceMemberEntry::ability.ne("comment"))
        .filter(AudienceMemberEntry::effect.ne("allow"))
        .order_by(AudienceMemberEntry::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (entries.total(), entries.previous_page_url(), entries.next_page_url());
    let mut items = Vec::new();
    for entry in entries.into_items() {
        let Some(part) = ProfilePart::of_subject(&entry.subject_type) else {
            continue;
        };
        items.push(ExceptionRow {
            id: entry.id,
            part: part.key(),
            person: visible_person(entry.member_id, owner).await?,
        });
    }

    Ok(Page {
        items,
        total,
        previous,
        next,
    })
}

/// How a change made on the screen ended.
pub enum Outcome {
    Done,
    NotFound,
    /// It would show more than now and the owner has not agreed to that.
    Widens(Widening),
}

pub async fn set_limited_mode(owner: u64, limited: bool, confirmed: bool) -> laravel::Result<Outcome> {
    db::transaction(async |_| {
        if !limited
            && !confirmed
            && let Some(profile) = profiles::find(owner).await?
        {
            let mut exceptions = Exceptions::of(owner).await?;
            let before = ProfileRules::new(stored(&profile)).except(&exceptions);
            exceptions.limited = false;
            let after = ProfileRules::new(stored(&profile)).except(&exceptions);
            let has_spellings = profile.latin_name.is_some() || profile.pronunciation.is_some();
            let widening = reach::widening(owner, &before, &after, has_spellings).await?;
            if !widening.is_empty() {
                return Ok(Outcome::Widens(widening));
            }
        }
        match policy::settings(owner).await? {
            Some(mut settings) => {
                update!(settings { limited_mode: limited }).await?;
            }
            None => {
                create!(PrivacySetting {
                    user_id: owner,
                    limited_mode: limited,
                    friend_list_mutual_only: true,
                    tag_review: true,
                    discoverable_by_email: false,
                    discoverable_by_phone: false,
                })
                .await?;
            }
        }

        Ok(Outcome::Done)
    })
    .await
}

/// Who may mention the owner, and whether a public mention waits for their consent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Mentions {
    pub audience: Audience,
    pub review: bool,
}

/// The audiences offered for mentions; `only_me` lets nobody.
pub const MENTION_AUDIENCES: [Audience; 3] = [Audience::Members, Audience::Friends, Audience::OnlyMe];

pub async fn mentions(owner: u64) -> laravel::Result<Mentions> {
    let stored = AudienceRule::first_where(
        AudienceRule::user_id.eq(owner)
            & AudienceRule::subject_type.eq(policy::MENTION)
            & AudienceRule::subject_id.eq(0)
            & AudienceRule::ability.eq("view"),
    )
    .await?;
    // A stored value this version does not know lets nobody.
    let audience = match stored {
        Some(row) => Audience::parse(&row.audience).unwrap_or(Audience::OnlyMe),
        None => Audience::Friends,
    };
    let review = policy::settings(owner)
        .await?
        .is_none_or(|settings| settings.tag_review);

    Ok(Mentions { audience, review })
}

pub async fn set_mentions(owner: u64, audience: Audience, review: bool) -> laravel::Result<()> {
    db::transaction(async |_| {
        let value = audience.as_str();
        let row = AudienceRule::first_where(
            AudienceRule::user_id.eq(owner)
                & AudienceRule::subject_type.eq(policy::MENTION)
                & AudienceRule::subject_id.eq(0)
                & AudienceRule::ability.eq("view"),
        )
        .await?;
        match row {
            Some(mut row) => {
                update!(row { audience: value }).await?;
            }
            None => {
                create!(AudienceRule {
                    user_id: owner,
                    subject_type: policy::MENTION,
                    ability: "view",
                    audience: value,
                    shareable: false,
                })
                .await?;
            }
        }
        match policy::settings(owner).await? {
            Some(mut settings) => {
                update!(settings { tag_review: review }).await?;
            }
            None => {
                create!(PrivacySetting {
                    user_id: owner,
                    limited_mode: false,
                    friend_list_mutual_only: true,
                    tag_review: review,
                    discoverable_by_email: false,
                    discoverable_by_phone: false,
                })
                .await?;
            }
        }

        Ok(())
    })
    .await
}

/// Who may see one of the owner's lists of people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ListAudience {
    /// Signed-out visitors never reach these lists, so this means all members.
    Everyone,
    Members,
    Friends,
    /// The friends in the chosen circles only.
    Circles,
    OnlyMe,
}

#[derive(Clone, Debug, Serialize)]
pub struct ListRule {
    pub audience: ListAudience,
    /// Which circles, when the audience is circles.
    pub circles: Vec<u64>,
}

impl ListRule {
    /// How far the audience reaches, to tell widening from narrowing.
    fn width(&self) -> u8 {
        match self.audience {
            ListAudience::OnlyMe => 0,
            ListAudience::Circles => 1,
            ListAudience::Friends => 2,
            ListAudience::Members | ListAudience::Everyone => 3,
        }
    }

    fn opens_more_than(&self, before: &Self) -> bool {
        let new_circle = self.audience == ListAudience::Circles
            && before.audience == ListAudience::Circles
            && self.circles.iter().any(|circle| !before.circles.contains(circle));

        self.width() > before.width() || new_circle
    }
}

async fn list_rule(owner: u64, subject: &str, default: Audience) -> laravel::Result<ListRule> {
    let rule = policy::stored_rule(owner, subject, "view", default).await?;
    let audience = match rule.audience {
        Some(Audience::Everyone | Audience::Members) => ListAudience::Members,
        Some(Audience::Friends) => ListAudience::Friends,
        Some(Audience::Custom) => ListAudience::Circles,
        _ => ListAudience::OnlyMe,
    };

    Ok(ListRule {
        audience,
        circles: lists::allowed(owner, subject).await?,
    })
}

/// Who sees the owner's friend list, and whether a permitted visitor gets only the friends
/// they share with the owner.
pub async fn friend_list(owner: u64) -> laravel::Result<(ListRule, bool)> {
    Ok((
        list_rule(owner, policy::FRIEND_LIST, Audience::Friends).await?,
        policy::friend_list_mutual_only(owner).await?,
    ))
}

/// Who sees whom the owner follows and who follows them.
pub async fn follow_list(owner: u64) -> laravel::Result<ListRule> {
    list_rule(owner, policy::FOLLOW_LIST, Audience::OnlyMe).await
}

async fn store_list(owner: u64, subject: &str, before: &ListRule, rule: &ListRule) -> laravel::Result<()> {
    if rule.audience == ListAudience::Circles {
        let own: Vec<u64> = circles::of(owner).await?.iter().map(|circle| circle.id).collect();
        let chosen: Vec<u64> = rule.circles.iter().copied().filter(|id| own.contains(id)).collect();
        lists::set_allowed(owner, subject, &chosen).await?;
    }
    // An unchanged choice keeps a stored rule that this form cannot express.
    if rule.audience == before.audience {
        return Ok(());
    }
    let value = match rule.audience {
        ListAudience::Everyone | ListAudience::Members => Audience::Members,
        ListAudience::Friends => Audience::Friends,
        ListAudience::Circles => Audience::Custom,
        ListAudience::OnlyMe => Audience::OnlyMe,
    }
    .as_str();
    let row = AudienceRule::first_where(
        AudienceRule::user_id.eq(owner)
            & AudienceRule::subject_type.eq(subject)
            & AudienceRule::subject_id.eq(0)
            & AudienceRule::ability.eq("view"),
    )
    .await?;
    match row {
        Some(mut row) => {
            update!(row { audience: value }).await?;
        }
        None => {
            create!(AudienceRule {
                user_id: owner,
                subject_type: subject,
                ability: "view",
                audience: value,
            })
            .await?;
        }
    }

    Ok(())
}

/// Stores who sees the friend list and, if given, the follow lists. Showing more of either
/// needs `confirmed`, and nothing is saved without it.
pub async fn set_lists(
    owner: u64,
    friend: ListRule,
    mutual_only: bool,
    follow: Option<ListRule>,
    confirmed: bool,
) -> laravel::Result<Outcome> {
    db::transaction(async |_| {
        let (friend_now, mutual_now) = friend_list(owner).await?;
        let follow_now = follow_list(owner).await?;
        let opens = friend.opens_more_than(&friend_now)
            || (mutual_now && !mutual_only && friend.audience != ListAudience::OnlyMe)
            || follow.as_ref().is_some_and(|rule| rule.opens_more_than(&follow_now));
        if opens && !confirmed {
            return Ok(Outcome::Widens(Widening::default()));
        }
        store_list(owner, policy::FRIEND_LIST, &friend_now, &friend).await?;
        if let Some(rule) = &follow {
            store_list(owner, policy::FOLLOW_LIST, &follow_now, rule).await?;
        }
        match policy::settings(owner).await? {
            Some(mut settings) => {
                update!(settings {
                    friend_list_mutual_only: mutual_only
                })
                .await?;
            }
            None => {
                create!(PrivacySetting {
                    user_id: owner,
                    limited_mode: false,
                    friend_list_mutual_only: mutual_only,
                    tag_review: true,
                    discoverable_by_email: false,
                    discoverable_by_phone: false,
                })
                .await?;
            }
        }

        Ok(Outcome::Done)
    })
    .await
}

/// The account behind a handle. Every account that is shown to others at all is found,
/// whatever its owner lets the asker see: otherwise hiding one's own card from somebody would
/// keep that person from restricting one back. Nothing of the card comes with it.
async fn account_by_handle(handle: &str) -> laravel::Result<Option<(User, Profile)>> {
    let handle = handle.trim().trim_start_matches('@').to_lowercase();
    let Some(profile) = Profile::first_where(Profile::handle.eq(handle.as_str())).await? else {
        return Ok(None);
    };
    let user = User::find_or_fail(profile.user_id).await?;

    Ok(accounts::is_visible(&user).then_some((user, profile)))
}

pub enum Exclusion {
    Done,
    UnknownHandle,
    Yourself,
}

/// Keeps somebody out of a part of the owner's profile. Repeating it changes nothing.
pub async fn exclude(owner: u64, handle: &str, part: ProfilePart) -> laravel::Result<Exclusion> {
    let Some((member, _)) = account_by_handle(handle).await? else {
        return Ok(Exclusion::UnknownHandle);
    };
    if member.id == owner {
        return Ok(Exclusion::Yourself);
    }
    db::transaction(async |_| {
        let entry = AudienceMemberEntry::first_or_create(
            AudienceMemberEntry::user_id.eq(owner)
                & AudienceMemberEntry::member_id.eq(member.id)
                & AudienceMemberEntry::subject_type.eq(part.subject_type())
                & AudienceMemberEntry::subject_id.eq(0)
                & AudienceMemberEntry::ability.eq("view"),
            create!(AudienceMemberEntry {
                user_id: owner,
                member_id: member.id,
                subject_type: part.subject_type(),
                subject_id: 0_u64,
                ability: "view",
                effect: "deny",
            }),
        )
        .await?;
        // A refusal wins over an earlier permission for the same person.
        if entry.effect != "deny" {
            let mut entry = entry;
            update!(entry { effect: "deny" }).await?;
        }

        Ok(Exclusion::Done)
    })
    .await
}

/// Lets an excluded person back in. Only the owner's own entries exist for them.
pub async fn remove_exception(owner: u64, id: u64, confirmed: bool) -> laravel::Result<Outcome> {
    db::transaction(async |_| {
        let subjects = ProfilePart::ALL.map(ProfilePart::subject_type);
        let Some(entry) = AudienceMemberEntry::first_where(
            AudienceMemberEntry::id.eq(id)
                & AudienceMemberEntry::user_id.eq(owner)
                & AudienceMemberEntry::subject_type.is_in(subjects),
        )
        .await?
        else {
            return Ok(Outcome::NotFound);
        };
        if !confirmed && let Some(profile) = profiles::find(owner).await? {
            let mut exceptions = Exceptions::of(owner).await?;
            let before = ProfileRules::new(stored(&profile)).except(&exceptions);
            exceptions.entries.retain(|kept| kept.id != id);
            let after = ProfileRules::new(stored(&profile)).except(&exceptions);
            let widening = reach::widening(owner, &before, &after, false).await?;
            if !widening.is_empty() {
                return Ok(Outcome::Widens(widening));
            }
        }
        entry.delete().await?;

        Ok(Outcome::Done)
    })
    .await
}

#[derive(Debug, Serialize)]
pub struct PartDecision {
    pub part: &'static str,
    pub allowed: bool,
    pub reason: Reason,
}

/// What one person sees of the owner's profile and why. For the owner's eyes only.
#[derive(Debug, Serialize)]
pub struct Explanation {
    pub handle: String,
    /// Absent when the owner may not see that person's card.
    pub name: Option<String>,
    pub parts: Vec<PartDecision>,
}

pub async fn explain(owner: u64, handle: &str) -> laravel::Result<Option<Explanation>> {
    let Some((person, address)) = account_by_handle(handle).await? else {
        return Ok(None);
    };
    let Some(profile) = profiles::find(owner).await? else {
        return Ok(None);
    };
    let rules = ProfileRules::of(&profile).await?;
    let mut relation = relation(owner, Some(person.id)).await?;
    // Only the owner's own block is a reason. A block against them answers as without one.
    if relation.blocked && blocking::blocked_by(owner, person.id).await?.is_none() {
        relation.blocked = false;
    }
    let name = profiles::card_for(&person, &address, Some(owner))
        .await?
        .map(|card| card.name);

    Ok(Some(Explanation {
        handle: address.handle,
        name,
        parts: ProfilePart::ALL
            .into_iter()
            .map(|part| {
                let decision = rules.decide(part, &relation);
                PartDecision {
                    part: part.key(),
                    allowed: decision.allowed,
                    reason: decision.reason,
                }
            })
            .collect(),
    }))
}

/// Keeps the form's choice as stored text; an absent one leaves the stored value.
pub fn chosen(choice: Option<OfferedAudience>, stored: &str) -> &str {
    choice.map_or(stored, |choice| Audience::from(choice).as_str())
}

/// Who reads and comments on the owner's next posts, and whether they may be passed on.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PostDefaults {
    pub view: Audience,
    pub comment: Audience,
    pub shareable: bool,
}

pub async fn post_defaults(owner: u64) -> laravel::Result<PostDefaults> {
    let (view, comment) = policy::new_post_rules(owner).await?;

    Ok(PostDefaults {
        view: view.audience.unwrap_or(Audience::OnlyMe),
        comment: comment.audience.unwrap_or(Audience::OnlyMe),
        shareable: view.shareable,
    })
}

/// From the narrowest to the widest, to tell widening from narrowing.
fn breadth(audience: Audience) -> u8 {
    match audience {
        Audience::OnlyMe => 0,
        Audience::Custom | Audience::Close => 1,
        Audience::Friends => 2,
        Audience::Members => 3,
        Audience::Everyone => 4,
    }
}

async fn store_default(owner: u64, ability: &str, audience: Audience, shareable: bool) -> laravel::Result<()> {
    let row = AudienceRule::first_where(
        AudienceRule::user_id.eq(owner)
            & AudienceRule::subject_type.eq(policy::DEFAULT_POST)
            & AudienceRule::subject_id.eq(0)
            & AudienceRule::ability.eq(ability),
    )
    .await?;
    let value = audience.as_str();
    match row {
        Some(mut row) => {
            update!(row {
                audience: value,
                shareable: shareable
            })
            .await?;
        }
        None => {
            create!(AudienceRule {
                user_id: owner,
                subject_type: policy::DEFAULT_POST,
                ability: ability,
                audience: value,
                shareable: shareable,
            })
            .await?;
        }
    }

    Ok(())
}

/// Stores the defaults for new posts. Old posts keep their own. A default that opens more
/// than before needs `confirmed`.
pub async fn set_post_defaults(
    owner: u64,
    view: Audience,
    comment: Audience,
    shareable: bool,
    confirmed: bool,
) -> laravel::Result<Outcome> {
    shared::then_changed(Source::Own(owner), async {
        db::transaction(async |_| {
            let now = post_defaults(owner).await?;
            let opens = breadth(view) > breadth(now.view)
                || breadth(comment) > breadth(now.comment)
                || (shareable && !now.shareable);
            if opens && !confirmed {
                return Ok(Outcome::Widens(Widening::default()));
            }
            store_default(owner, "view", view, shareable).await?;
            store_default(owner, "comment", comment, shareable).await?;

            Ok(Outcome::Done)
        })
        .await
    })
    .await
}
