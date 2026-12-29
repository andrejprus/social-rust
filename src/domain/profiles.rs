//! Profiles: handles and who may see what.

use laravel::db;
use laravel::model::update;
use serde::Serialize;

use crate::domain::handles;
use crate::models::{AVATAR_PATH, Audience, Profile, User};

/// Whether `handle` is a valid key, already lowercase. The rules live in `domain::handles`.
pub fn handle_is_well_formed(handle: &str) -> bool {
    handles::parse(handle).is_ok_and(|parsed| parsed.key == handle)
}

/// Whether `user` may take `handle`: nobody else holds it now or has it reserved.
pub async fn handle_is_free(handle: &str, user: u64) -> laravel::Result<bool> {
    handles::is_free(handle, user).await
}

pub async fn find(user: u64) -> laravel::Result<Option<Profile>> {
    Profile::first_where(Profile::user_id.eq(user)).await
}

#[derive(Clone, Copy)]
pub struct Audiences {
    pub card: Audience,
    pub bio: Audience,
    pub birth_date: Audience,
    pub gender: Audience,
}

/// Changes the owner's profile. A new handle follows `handles::rename`.
/// Returns `false`, changing nothing, when the handle may not be taken.
/// `also` runs in the same transaction.
pub async fn change(
    user: u64,
    handle: &str,
    bio: Option<String>,
    audiences: Audiences,
    also: impl AsyncFnOnce() -> laravel::Result<()>,
) -> laravel::Result<bool> {
    let changed = db::transaction(async |_| {
        let Some(mut profile) = find(user).await? else {
            return Ok(false);
        };
        // The form sends the key; an unchanged one must not reset the chosen spelling.
        if profile.handle != handle {
            let Ok(wanted) = handles::parse(handle) else {
                return Ok(false);
            };
            if handles::rename(&mut profile, &wanted, false).await?.is_err() {
                return Ok(false);
            }
        }
        update!(profile {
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

pub fn viewer(visitor: Option<u64>, owner: u64) -> Viewer {
    match visitor {
        None => Viewer::Guest,
        Some(id) if id == owner => Viewer::Owner,
        Some(_) => Viewer::Member,
    }
}

/// What one visitor sees of a profile. Fields they may not see are absent.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicCard {
    pub id: u64,
    pub name: String,
    pub latin_name: Option<String>,
    pub pronunciation: Option<String>,
    pub handle: String,
    pub avatar_url: Option<String>,
    pub bio: Option<String>,
    pub birth_date: Option<String>,
    pub gender: Option<String>,
}

pub fn public_card(user: &User, profile: &Profile, viewer: Viewer) -> Option<PublicCard> {
    let audiences = Audiences {
        card: profile.card_audience,
        bio: profile.bio_audience,
        birth_date: profile.birth_date_audience,
        gender: profile.gender_audience,
    };

    card_of(
        user,
        &handles::shown(profile),
        profile.bio.as_deref(),
        audiences,
        viewer,
    )
    .map(|card| PublicCard {
        latin_name: profile.latin_name.clone(),
        pronunciation: profile.pronunciation.clone(),
        ..card
    })
}

/// The same rules for a profile that is not stored yet.
pub fn card_of(
    user: &User,
    handle: &str,
    bio: Option<&str>,
    audiences: Audiences,
    viewer: Viewer,
) -> Option<PublicCard> {
    if !may_see(viewer, audiences.card) {
        return None;
    }
    let visible = |audience| may_see(viewer, audience);

    Some(PublicCard {
        id: user.id,
        name: user.name.clone(),
        latin_name: None,
        pronunciation: None,
        handle: handle.to_owned(),
        avatar_url: avatar_url(user),
        bio: bio.filter(|_| visible(audiences.bio)).map(str::to_owned),
        birth_date: user
            .birth_date
            .filter(|_| visible(audiences.birth_date))
            .map(|date| date.to_string()),
        gender: user.gender.clone().filter(|_| visible(audiences.gender)),
    })
}

/// The card behind `handle` for a visitor, or `None` when there is nothing to show them.
pub async fn card_by_handle(handle: &str, visitor: Option<u64>) -> laravel::Result<Option<(PublicCard, Viewer)>> {
    let Some(profile) = Profile::first_where(Profile::handle.eq(handle)).await? else {
        return Ok(None);
    };
    let user = User::find_or_fail(profile.user_id).await?;
    let viewer = viewer(visitor, user.id);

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
