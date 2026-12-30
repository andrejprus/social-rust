//! Circles named in audience rules. Whatever happens to a circle or its members, nobody who
//! was kept out by one gets in because of it.

use laravel::model::{create, update};

use crate::domain::{posts, presence};
use crate::models::{Audience, AudienceListEntry, AudienceMemberEntry, AudienceRule, CircleMember};

/// Keeps one person out of everything the circle keeps out, before they leave it.
pub async fn keep_excluded(owner: u64, list: u64, member: u64) -> laravel::Result<()> {
    posts::audience::keep_excluded(owner, list, member).await?;
    let denying = AudienceListEntry::query()
        .filter(AudienceListEntry::user_id.eq(owner))
        .filter(AudienceListEntry::list_id.eq(list))
        .filter(AudienceListEntry::effect.ne("allow"))
        .get()
        .await?;
    for entry in denying.iter() {
        let mut own = AudienceMemberEntry::first_or_create(
            AudienceMemberEntry::user_id.eq(owner)
                & AudienceMemberEntry::member_id.eq(member)
                & AudienceMemberEntry::subject_type.eq(entry.subject_type.as_str())
                & AudienceMemberEntry::subject_id.eq(entry.subject_id)
                & AudienceMemberEntry::ability.eq(entry.ability.as_str()),
            create!(AudienceMemberEntry {
                user_id: owner,
                member_id: member,
                subject_type: entry.subject_type.clone(),
                subject_id: entry.subject_id,
                ability: entry.ability.clone(),
                effect: "deny",
            }),
        )
        .await?;
        if own.effect != "deny" {
            update!(own { effect: "deny" }).await?;
        }
    }

    Ok(())
}

/// Called before a circle goes: exclusions stay on each member, permissions go with it. With
/// `replacement` the rules name that circle instead.
pub async fn on_list_deleted(owner: u64, list: u64, replacement: Option<u64>) -> laravel::Result<()> {
    for member in CircleMember::query()
        .filter(CircleMember::circle_id.eq(list))
        .get()
        .await?
        .iter()
    {
        keep_excluded(owner, list, member.member_id).await?;
    }
    posts::audience::on_circle_deleted(owner, list, replacement).await?;
    let entries = AudienceListEntry::query()
        .filter(AudienceListEntry::user_id.eq(owner) & AudienceListEntry::list_id.eq(list))
        .get()
        .await?;
    for entry in entries.into_iter() {
        let Some(replacement) = replacement else {
            entry.delete().await?;
            continue;
        };
        let taken = AudienceListEntry::query()
            .filter(AudienceListEntry::user_id.eq(owner))
            .filter(AudienceListEntry::list_id.eq(replacement))
            .filter(AudienceListEntry::subject_type.eq(entry.subject_type.as_str()))
            .filter(AudienceListEntry::subject_id.eq(entry.subject_id))
            .filter(AudienceListEntry::ability.eq(entry.ability.as_str()))
            .first()
            .await?;
        match taken {
            // The replacement is named already: a refusal on either side stays.
            Some(mut kept) => {
                if entry.effect != "allow" {
                    let effect = entry.effect.clone();
                    update!(kept { effect: effect }).await?;
                }
                entry.delete().await?;
            }
            None => {
                let mut entry = entry;
                update!(entry { list_id: replacement }).await?;
            }
        }
    }

    Ok(())
}

/// Stands for the owner's posts among the subjects.
pub const POSTS: &str = "posts";

/// The subjects whose rules the circle counts in now. A permission is only read while the
/// audience is the chosen circles; an exclusion always.
pub async fn used_in(owner: u64, list: u64) -> laravel::Result<Vec<String>> {
    let entries = AudienceListEntry::query()
        .filter(AudienceListEntry::user_id.eq(owner) & AudienceListEntry::list_id.eq(list))
        .get()
        .await?;
    let mut subjects = Vec::new();
    for entry in entries.iter() {
        let counts = entry.effect != "allow"
            || AudienceRule::query()
                .filter(AudienceRule::user_id.eq(owner))
                .filter(AudienceRule::subject_type.eq(entry.subject_type.as_str()))
                .filter(AudienceRule::subject_id.eq(entry.subject_id))
                .filter(AudienceRule::ability.eq(entry.ability.as_str()))
                .filter(AudienceRule::audience.eq(Audience::Custom.as_str()))
                .first()
                .await?
                .is_some()
            // Who sees the online status is kept with the status settings, not as a rule.
            || (entry.subject_type == presence::SUBJECT
                && presence::settings(owner).await?.is_some_and(|row| row.audience == "circles"));
        if counts {
            subjects.push(entry.subject_type.clone());
        }
    }
    if posts::audience::uses_circle(owner, list).await? {
        subjects.push(POSTS.to_owned());
    }
    subjects.sort();
    subjects.dedup();

    Ok(subjects)
}

/// The circles one subject lets in.
pub async fn allowed(owner: u64, subject_type: &str) -> laravel::Result<Vec<u64>> {
    Ok(AudienceListEntry::query()
        .filter(AudienceListEntry::user_id.eq(owner))
        .filter(AudienceListEntry::subject_type.eq(subject_type))
        .filter(AudienceListEntry::subject_id.eq(0))
        .filter(AudienceListEntry::effect.eq("allow"))
        .order_by(AudienceListEntry::list_id)
        .get()
        .await?
        .iter()
        .map(|entry| entry.list_id)
        .collect())
}

/// Lets exactly these circles in. The caller has checked that they are the owner's.
pub async fn set_allowed(owner: u64, subject_type: &str, lists: &[u64]) -> laravel::Result<()> {
    let entries = AudienceListEntry::query()
        .filter(AudienceListEntry::user_id.eq(owner))
        .filter(AudienceListEntry::subject_type.eq(subject_type))
        .filter(AudienceListEntry::subject_id.eq(0))
        .filter(AudienceListEntry::effect.eq("allow"))
        .get()
        .await?;
    let mut kept = Vec::new();
    for entry in entries.into_iter() {
        if lists.contains(&entry.list_id) {
            kept.push(entry.list_id);
        } else {
            entry.delete().await?;
        }
    }
    for list in lists.iter().filter(|list| !kept.contains(list)) {
        AudienceListEntry::first_or_create(
            AudienceListEntry::user_id.eq(owner)
                & AudienceListEntry::list_id.eq(*list)
                & AudienceListEntry::subject_type.eq(subject_type)
                & AudienceListEntry::subject_id.eq(0)
                & AudienceListEntry::ability.eq("view"),
            create!(AudienceListEntry {
                user_id: owner,
                list_id: *list,
                subject_type: subject_type,
                subject_id: 0_u64,
                ability: "view",
                effect: "allow",
            }),
        )
        .await?;
    }

    Ok(())
}
