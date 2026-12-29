//! Profiles: the onboarding questionnaire, handles, and who may see what.

use laravel::db;
use laravel::model::{create, update};
use serde::Serialize;

use crate::models::{AVATAR_PATH, AccountStatus, Audience, HandleHistory, Profile, ProfileDraft, User};

const RESERVED_HANDLES: [&str; 12] = [
    "admin",
    "administrator",
    "moderator",
    "support",
    "system",
    "settings",
    "login",
    "register",
    "onboarding",
    "people",
    "feed",
    "socialrust",
];

/// 3 to 30 characters of a-z, 0-9 and underscore, not starting with an underscore.
pub fn handle_is_well_formed(handle: &str) -> bool {
    (3..=30).contains(&handle.len())
        && !handle.starts_with('_')
        && handle
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !RESERVED_HANDLES.contains(&handle)
}

/// Whether `user` may take `handle`: nobody else holds it now or held it before.
pub async fn handle_is_free(handle: &str, user: u64) -> laravel::Result<bool> {
    let taken = Profile::first_where(Profile::handle.eq(handle))
        .await?
        .is_some_and(|profile| profile.user_id != user);
    let used_before = HandleHistory::first_where(HandleHistory::handle.eq(handle))
        .await?
        .is_some_and(|history| history.user_id != user);

    Ok(!taken && !used_before)
}

pub async fn find(user: u64) -> laravel::Result<Option<Profile>> {
    Profile::first_where(Profile::user_id.eq(user)).await
}

/// The questionnaire of `user`, started on first use.
pub async fn draft(user: u64) -> laravel::Result<ProfileDraft> {
    if let Some(draft) = ProfileDraft::first_where(ProfileDraft::user_id.eq(user)).await? {
        return Ok(draft);
    }
    create!(ProfileDraft {
        user_id: user,
        version: 1,
        card_audience: Audience::Members,
        bio_audience: Audience::Members,
        birth_date_audience: Audience::OnlyMe,
        gender_audience: Audience::OnlyMe,
    })
    .await
}

pub enum Step {
    About { handle: String, bio: Option<String> },
    Privacy(Audiences),
}

#[derive(Clone, Copy)]
pub struct Audiences {
    pub card: Audience,
    pub bio: Audience,
    pub birth_date: Audience,
    pub gender: Audience,
}

/// Saves one step unless the draft changed since `version` was read.
pub async fn save_step(user: u64, version: i64, step: Step) -> laravel::Result<bool> {
    let draft = draft(user).await?;
    let update = ProfileDraft::query()
        .filter(ProfileDraft::id.eq(draft.id))
        .filter(ProfileDraft::version.eq(version))
        .update()
        .version(version + 1);
    let changed = match step {
        Step::About { handle, bio } => update.handle(Some(handle)).bio(bio).await?,
        Step::Privacy(audiences) => {
            update
                .card_audience(audiences.card)
                .bio_audience(audiences.bio)
                .birth_date_audience(audiences.birth_date)
                .gender_audience(audiences.gender)
                .await?
        }
    };

    Ok(changed == 1)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Finish {
    Done,
    /// The handle is missing or was taken meanwhile.
    NeedsHandle,
}

/// Turns the draft into the profile. Safe to repeat.
pub async fn finish(mut user: User) -> laravel::Result<Finish> {
    if find(user.id).await?.is_some() {
        return Ok(Finish::Done);
    }
    let draft = draft(user.id).await?;
    let Some(handle) = draft.handle.clone().filter(|handle| handle_is_well_formed(handle)) else {
        return Ok(Finish::NeedsHandle);
    };
    if !handle_is_free(&handle, user.id).await? {
        return Ok(Finish::NeedsHandle);
    }

    let created = db::transaction(async |_| {
        create!(Profile {
            user_id: user.id,
            handle: &handle,
            bio: draft.bio.clone(),
            card_audience: draft.card_audience,
            bio_audience: draft.bio_audience,
            birth_date_audience: draft.birth_date_audience,
            gender_audience: draft.gender_audience,
        })
        .await?;
        ProfileDraft::query()
            .filter(ProfileDraft::id.eq(draft.id))
            .delete()
            .await?;
        update!(user {
            status: AccountStatus::Active
        })
        .await
    })
    .await;

    match created {
        Ok(()) => Ok(Finish::Done),
        // A repeated or competing request got there first.
        Err(error) if db::is_unique_violation(&error) => Ok(match find(user.id).await? {
            Some(_) => Finish::Done,
            None => Finish::NeedsHandle,
        }),
        Err(error) => Err(error),
    }
}

/// Changes the owner's profile, remembering the previous handle so nobody else can take it.
/// Returns `false`, changing nothing, when the handle is not available.
/// `also` runs in the same transaction.
pub async fn change(
    user: u64,
    handle: &str,
    bio: Option<String>,
    audiences: Audiences,
    also: impl AsyncFnOnce() -> laravel::Result<()>,
) -> laravel::Result<bool> {
    let changed = db::transaction(async |_| {
        if !handle_is_free(handle, user).await? {
            return Ok(false);
        }
        let Some(mut profile) = find(user).await? else {
            return Ok(false);
        };
        if profile.handle != handle {
            create!(HandleHistory {
                user_id: user,
                handle: &profile.handle,
            })
            .await?;
        }
        update!(profile {
            handle: handle,
            bio: bio,
            card_audience: audiences.card,
            bio_audience: audiences.bio,
            birth_date_audience: audiences.birth_date,
            gender_audience: audiences.gender,
        })
        .await?;
        also().await?;

        Ok(true)
    })
    .await;

    match changed {
        Err(error) if db::is_unique_violation(&error) => Ok(false),
        other => other,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    Guest,
    Member,
    Owner,
}

fn may_see(viewer: Viewer, audience: Audience) -> bool {
    match audience {
        Audience::Everyone => true,
        Audience::Members => viewer != Viewer::Guest,
        Audience::OnlyMe => viewer == Viewer::Owner,
    }
}

/// What one visitor sees of a profile. Fields they may not see are absent.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicCard {
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub birth_date: Option<String>,
    pub gender: Option<String>,
}

pub fn public_card(user: &User, profile: &Profile, viewer: Viewer) -> Option<PublicCard> {
    if !may_see(viewer, profile.card_audience) {
        return None;
    }
    let visible = |audience| may_see(viewer, audience);

    Some(PublicCard {
        name: user.name.clone(),
        handle: profile.handle.clone(),
        avatar_url: avatar_url(user),
        bio: profile.bio.clone().filter(|_| visible(profile.bio_audience)),
        birth_date: user
            .birth_date
            .filter(|_| visible(profile.birth_date_audience))
            .map(|date| date.to_string()),
        gender: user.gender.clone().filter(|_| visible(profile.gender_audience)),
    })
}

/// The card behind `handle` for a visitor, or `None` when there is nothing to show them.
pub async fn card_by_handle(handle: &str, visitor: Option<u64>) -> laravel::Result<Option<(PublicCard, Viewer)>> {
    let Some(profile) = Profile::first_where(Profile::handle.eq(handle)).await? else {
        return Ok(None);
    };
    let user = User::find_or_fail(profile.user_id).await?;
    let viewer = match visitor {
        None => Viewer::Guest,
        Some(id) if id == user.id => Viewer::Owner,
        Some(_) => Viewer::Member,
    };

    Ok(public_card(&user, &profile, viewer).map(|card| (card, viewer)))
}

fn avatar_url(user: &User) -> Option<String> {
    user.avatar.as_ref().map(|path| format!("{AVATAR_PATH}/{path}"))
}

/// The logged-in person's own data, as pages receive it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: u64,
    pub first_name: String,
    pub last_name: String,
    pub name: String,
    pub email: String,
    pub handle: Option<String>,
    pub birth_date: Option<String>,
    pub gender: Option<String>,
    pub avatar_url: Option<String>,
    pub verified: bool,
    pub two_factor: bool,
    pub joined_at: String,
}

pub async fn account(user: &User) -> laravel::Result<Account> {
    Ok(Account {
        id: user.id,
        first_name: user.first_name.clone(),
        last_name: user.last_name.clone(),
        name: user.name.clone(),
        email: user.email.clone(),
        handle: find(user.id).await?.map(|profile| profile.handle),
        birth_date: user.birth_date.map(|date| date.to_string()),
        gender: user.gender.clone(),
        avatar_url: avatar_url(user),
        verified: user.email_verified_at.is_some(),
        two_factor: user.two_factor.is_some(),
        joined_at: user.created_at.to_string(),
    })
}
