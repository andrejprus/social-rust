use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Audience, AudienceMemberEntry, AudienceRule, PrivacySetting, User};

use super::{Demo, ensure_not_production};

async fn demo_user(number: usize) -> laravel::Result<Option<User>> {
    User::first_where(User::email.eq(format!("user{number}@example.com"))).await
}

/// Privacy switches, defaults for what is published later, and a few exclusions.
pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    for (number, demo) in (1_usize..).zip(demos) {
        let next = number % demos.len() + 1;
        let (Some(user), Some(other)) = (demo_user(number).await?, demo_user(next).await?) else {
            continue;
        };
        PrivacySetting::first_or_create(
            PrivacySetting::user_id.eq(user.id),
            create!(PrivacySetting {
                user_id: user.id,
                limited_mode: number == demos.len(),
                friend_list_mutual_only: number % 3 != 0,
                tag_review: number % 4 != 0,
                discoverable_by_email: number % 2 == 0,
                discoverable_by_phone: false,
            }),
        )
        .await?;

        let posts = [
            Audience::Friends,
            Audience::Members,
            Audience::Everyone,
            Audience::OnlyMe,
        ][number % 4];
        let mentions = [Audience::Friends, Audience::Members, Audience::OnlyMe][number % 3];
        let friends = [Audience::Friends, Audience::Members][number % 2];
        let follows = [Audience::OnlyMe, Audience::Friends, Audience::Members][number % 3];
        for (subject_type, ability, audience) in [
            ("default_post", "view", posts),
            ("default_post", "comment", Audience::Friends),
            ("mention", "view", mentions),
            ("friend_list", "view", friends),
            ("follow_list", "view", follows),
        ] {
            AudienceRule::first_or_create(
                AudienceRule::user_id.eq(user.id)
                    & AudienceRule::subject_type.eq(subject_type)
                    & AudienceRule::subject_id.eq(0)
                    & AudienceRule::ability.eq(ability),
                create!(AudienceRule {
                    user_id: user.id,
                    subject_type: subject_type,
                    subject_id: 0_u64,
                    ability: ability,
                    audience: audience.as_str(),
                    group_id: 0_u64,
                    shareable: audience == Audience::Everyone,
                }),
            )
            .await?;
        }

        exclude(user.id, other.id, "default_post").await?;
        // Only where signed-out visitors did not see the date anyway: an exclusion hides it from them too.
        if demo.audiences[2] != Audience::Everyone {
            exclude(user.id, other.id, "profile_birth_date").await?;
        }
    }

    Ok(())
}

async fn exclude(owner: u64, member: u64, subject_type: &str) -> laravel::Result<()> {
    AudienceMemberEntry::first_or_create(
        AudienceMemberEntry::user_id.eq(owner)
            & AudienceMemberEntry::member_id.eq(member)
            & AudienceMemberEntry::subject_type.eq(subject_type)
            & AudienceMemberEntry::subject_id.eq(0)
            & AudienceMemberEntry::ability.eq("view"),
        create!(AudienceMemberEntry {
            user_id: owner,
            member_id: member,
            subject_type: subject_type,
            subject_id: 0_u64,
            ability: "view",
            effect: "deny",
        }),
    )
    .await?;

    Ok(())
}

/// Rules the screens rarely show: no settings at all, a value nobody understands, a chosen
/// few, and a permission that an exclusion overrules.
#[seeder]
pub async fn privacy_states() -> laravel::Result<()> {
    ensure_not_production(&laravel::config().app.env)?;

    let account = || create!(User::factory() { password: laravel::str::random(40) });
    // Nothing stored: every default applies.
    account().await?;
    let (owner, member) = (account().await?.id, account().await?.id);
    create!(AudienceRule::factory().unknown() { user_id: owner, subject_type: "mention" }).await?;
    create!(AudienceRule::factory().custom() { user_id: owner, subject_type: "friend_list" }).await?;
    create!(AudienceMemberEntry::factory() { user_id: owner, member_id: member, subject_type: "friend_list" }).await?;
    create!(AudienceMemberEntry::factory().deny() { user_id: owner, member_id: member, subject_type: "profile_card" })
        .await?;

    Ok(())
}
