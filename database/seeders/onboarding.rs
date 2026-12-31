use laravel::db::seeder;
use laravel::model::{create, update};

use crate::domain::onboarding;
use crate::models::{AccountStatus, Audience, ProfileDraft, Step, User, UserInterest};

use super::ensure_not_production;

/// The finished questionnaire behind a demo profile, with the interests picked after it.
pub(super) async fn completed(
    user: &User,
    handle: &str,
    bio: &str,
    audiences: [Audience; 4],
    number: usize,
) -> laravel::Result<()> {
    fill(user, handle, bio, audiences, Step::Summary, true).await?;

    let offered = onboarding::offered_interests();
    if offered.is_empty() {
        return Ok(());
    }
    for offset in 0..2 {
        let interest = &offered[(number + offset * 3) % offered.len()];
        let chosen = UserInterest::query()
            .filter(UserInterest::user_id.eq(user.id))
            .filter(UserInterest::interest.eq(interest));
        if chosen.first().await?.is_none() {
            create!(UserInterest {
                user_id: user.id,
                interest: interest,
            })
            .await?;
        }
    }

    Ok(())
}

async fn fill(
    user: &User,
    handle: &str,
    bio: &str,
    audiences: [Audience; 4],
    step: Step,
    done: bool,
) -> laravel::Result<()> {
    let [card, about, born, gender] = audiences.map(Audience::as_str);
    let now = laravel::now().timestamp();
    let mut draft = onboarding::draft(user.id).await?;
    update!(draft {
        handle: Some(handle.to_owned()),
        bio: Some(bio.to_owned()),
        card_audience: card,
        bio_audience: about,
        birth_date_audience: born,
        gender_audience: gender,
        step: Some(step),
        first_name: Some(user.first_name.clone()),
        last_name: Some(user.last_name.clone()),
        birth_date: user.birth_date,
        locale: Some("en".to_owned()),
        gender: Some(user.gender.clone().unwrap_or_default()),
        privacy_reviewed_at: (step == Step::Summary).then_some(now),
        completed_at: done.then_some(now),
        interests_chosen_at: done.then_some(now),
    })
    .await?;

    Ok(())
}

/// Questionnaires that are not finished: one half way through, and one whose handle somebody
/// else holds by now. Each gets an account of its own, with the password `password`.
#[seeder]
pub async fn questionnaire_states() -> laravel::Result<()> {
    ensure_not_production(&laravel::config().app.env)?;

    let [members, me] = [Audience::Members, Audience::OnlyMe];
    for (email, first, handle, step) in [
        ("newcomer@example.com", "Nora", "nora_newcomer", Step::About),
        ("conflict@example.com", "Cole", "emma_carter", Step::Summary),
    ] {
        if User::first_where(User::email.eq(email)).await?.is_none() {
            create!(User {
                first_name: first,
                last_name: "Walker",
                name: User::full_name(first, "Walker"),
                email: email,
                password: "password",
                status: AccountStatus::Active,
                newsletter: false,
            })
            .await?;
        }
        let Some(mut user) = User::first_where(User::email.eq(email)).await? else {
            continue;
        };
        let verified_at = user.email_verified_at.unwrap_or_else(|| laravel::now().timestamp());
        let born_on: laravel::time::civil::Date = "1995-06-15".parse()?;
        update!(user {
            email_verified_at: Some(verified_at),
            birth_date: Some(born_on),
        })
        .await?;
        if ProfileDraft::first_where(ProfileDraft::user_id.eq(user.id))
            .await?
            .is_none()
        {
            fill(&user, handle, "Just joined.", [members, members, me, me], step, false).await?;
        }
    }

    Ok(())
}
