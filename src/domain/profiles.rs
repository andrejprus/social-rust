//! Profiles: handles and who may see what.

use laravel::db;
use laravel::http::UploadedFile;
use laravel::model::update;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::domain::discovery::index;
use crate::domain::privacy::profile::{Exceptions, ProfilePart, ProfileRules, may_see_card, stored};
use crate::domain::privacy::reach::{self, Widening};
use crate::domain::privacy::{self, Relation};
use crate::domain::{accounts, background, blocking, handles, media, names};
use crate::models::{AVATAR_DISK, AVATAR_PATH, Audience, NameOrder, Profile, User};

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

/// The audiences the owner chose for the parts of their profile.
#[derive(Clone, Copy)]
pub struct Audiences {
    pub card: Audience,
    pub bio: Audience,
    pub birth_date: Audience,
    pub gender: Audience,
}

impl Audiences {
    pub fn stored(self) -> [&'static str; 4] {
        [self.card, self.bio, self.birth_date, self.gender].map(Audience::as_str)
    }
}

/// How a change of the profile ended. Only `Done` changed anything.
pub enum Change {
    Done,
    HandleTaken,
    /// It would show more than now and the owner has not agreed to that.
    Widens(Widening),
}

/// The facts about the owner that are kept on the account.
pub struct Identity {
    pub first_name: String,
    pub last_name: String,
    pub birth_date: Option<Date>,
    pub gender: Option<String>,
}

/// Changes the owner's profile. A new handle follows `handles::rename`. Showing anything to
/// somebody new needs `confirmed`.
pub async fn change(
    owner: &mut User,
    handle: &str,
    bio: Option<String>,
    audiences: Audiences,
    confirmed: bool,
    identity: Identity,
) -> laravel::Result<Change> {
    let user = owner.id;
    let changed = db::transaction(async |_| {
        let Some(mut profile) = find(user).await? else {
            return Ok(Change::HandleTaken);
        };
        if !confirmed {
            let exceptions = Exceptions::of(user).await?;
            let before = ProfileRules::new(stored(&profile)).except(&exceptions);
            let mut next = stored(&profile);
            next[..4].copy_from_slice(&audiences.stored());
            let after = ProfileRules::new(next).except(&exceptions);
            let widening = reach::widening(user, &before, &after, false).await?;
            if !widening.is_empty() {
                return Ok(Change::Widens(widening));
            }
        }
        // The form sends the key; an unchanged one must not reset the chosen spelling.
        if profile.handle != handle {
            let Ok(wanted) = handles::parse(handle) else {
                return Ok(Change::HandleTaken);
            };
            if handles::rename(&mut profile, &wanted, false).await?.is_err() {
                return Ok(Change::HandleTaken);
            }
        }
        let [card, about, born, gender] = audiences.stored();
        update!(profile {
            bio: bio,
            card_audience: card,
            bio_audience: about,
            birth_date_audience: born,
            gender_audience: gender,
        })
        .await?;
        let order = profile.name_order.unwrap_or(NameOrder::GivenFirst);
        update!(owner {
            first_name: &identity.first_name,
            last_name: &identity.last_name,
            name: names::display_name(&identity.first_name, &identity.last_name, order),
            birth_date: identity.birth_date,
            gender: identity.gender.clone(),
        })
        .await?;
        index::refresh(user).await?;

        Ok(Change::Done)
    })
    .await;

    match changed {
        Err(error) if db::is_unique_violation(&error) => Ok(Change::HandleTaken),
        other => other,
    }
}

/// Whether the stored photo exists and `visitor` may see the card it belongs to.
pub async fn may_see_photo(path: &str, visitor: Option<u64>) -> laravel::Result<bool> {
    let Some(owner) = User::first_where(User::avatar.eq(path)).await? else {
        return Ok(false);
    };

    may_see_card(&owner, visitor).await
}

/// Where a photo that was written anew lies. The mark tells [`clean_avatars`] to leave it be.
const CLEAN_AVATAR: &str = "users/clean-";

/// Writes a photo anew, without its metadata; `None` if it is not a picture that can be kept.
async fn keep_avatar(bytes: Vec<u8>) -> laravel::Result<Option<String>> {
    let stem = format!("{CLEAN_AVATAR}{}", laravel::str::random(24));

    Ok(media::keep_on(AVATAR_DISK, &stem, bytes).await?.map(|kept| kept.path))
}

/// Stores the new photo and removes the one it replaces; `false` if the file is not a picture
/// that can be kept.
pub async fn set_avatar(user: &mut User, photo: &UploadedFile) -> laravel::Result<bool> {
    let previous = user.avatar.clone();
    let Some(path) = keep_avatar(photo.bytes().await?.to_vec()).await? else {
        return Ok(false);
    };
    let saved = update!(user { avatar: path.clone() }).await;
    // A row that could not be written must not leave a file behind.
    if saved.is_err() {
        delete_avatar_file(Some(path)).await?;
    }
    saved?;
    delete_avatar_file(previous).await?;

    Ok(true)
}

/// What [`clean_avatars`] did.
#[derive(Debug, Default)]
pub struct Cleaned {
    pub rewritten: usize,
    /// The accounts whose photo is missing or cannot be read; theirs is left as it was.
    pub unreadable: Vec<u64>,
}

/// Writes anew the photos that were stored as they were uploaded. Safe to repeat.
pub async fn clean_avatars() -> laravel::Result<Cleaned> {
    let disk = storage::disk(AVATAR_DISK)?;
    let mut done = Cleaned::default();
    let mut users = User::query().filter(User::avatar.is_not_null()).lazy_by_id(100);
    while let Some(user) = users.try_next().await? {
        let Some(old) = user.avatar.filter(|path| !path.starts_with(CLEAN_AVATAR)) else {
            continue;
        };
        let new = match disk.exists(&old).await? {
            true => keep_avatar(disk.get(&old).await?.to_vec()).await?,
            false => None,
        };
        let Some(new) = new else {
            done.unreadable.push(user.id);
            continue;
        };
        // Only where the photo is still the one read: its owner may have changed it meanwhile.
        let replaced = User::query()
            .filter(User::id.eq(user.id))
            .filter(User::avatar.eq(old.as_str()))
            .update()
            .avatar(new.clone())
            .await?;
        if replaced == 0 {
            delete_avatar_file(Some(new)).await?;
        } else {
            delete_avatar_file(Some(old)).await?;
            done.rewritten += 1;
        }
    }

    Ok(done)
}

pub async fn remove_avatar(user: &mut User) -> laravel::Result<()> {
    let previous = user.avatar.clone();
    update!(user { avatar: None }).await?;

    delete_avatar_file(previous).await
}

pub(crate) async fn delete_avatar_file(path: Option<String>) -> laravel::Result<()> {
    if let Some(path) = path {
        storage::disk(AVATAR_DISK)?.delete(&path).await?;
    }

    Ok(())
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
    /// Filled where the whole profile is asked for, not in lists.
    pub details: Vec<background::Detail>,
}

pub fn public_card(user: &User, profile: &Profile, rules: &ProfileRules, relation: &Relation) -> Option<PublicCard> {
    let card = card_of(user, &handles::shown(profile), profile.bio.as_deref(), rules, relation)?;
    // The other spellings of the name are details, so limited mode keeps them back.
    if rules.limits(relation) {
        return Some(card);
    }

    Some(PublicCard {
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
    rules: &ProfileRules,
    relation: &Relation,
) -> Option<PublicCard> {
    let visible = |part| rules.decide(part, relation).allowed;
    if !visible(ProfilePart::Card) {
        return None;
    }

    Some(PublicCard {
        id: user.id,
        name: user.name.clone(),
        latin_name: None,
        pronunciation: None,
        handle: handle.to_owned(),
        avatar_url: avatar_url(user),
        bio: bio.filter(|_| visible(ProfilePart::Bio)).map(str::to_owned),
        birth_date: user
            .birth_date
            .filter(|_| visible(ProfilePart::BirthDate))
            .map(|date| date.to_string()),
        gender: user.gender.clone().filter(|_| visible(ProfilePart::Gender)),
        details: Vec::new(),
    })
}

/// [`public_card`] with the details `relation` may see.
pub async fn full_card(
    user: &User,
    profile: &Profile,
    rules: &ProfileRules,
    relation: &Relation,
) -> laravel::Result<Option<PublicCard>> {
    let Some(mut card) = public_card(user, profile, rules, relation) else {
        return Ok(None);
    };
    card.details = background::shown(profile, rules, relation).await?;

    Ok(Some(card))
}

/// What `visitor` may see of one profile, if anything.
pub async fn card_for(user: &User, profile: &Profile, visitor: Option<u64>) -> laravel::Result<Option<PublicCard>> {
    if visitor != Some(user.id) && !accounts::is_visible(user) {
        return Ok(None);
    }
    let rules = ProfileRules::of(profile).await?;
    let relation = privacy::relation(user.id, visitor).await?;

    full_card(user, profile, &rules, &relation).await
}

/// What a visitor finds at the address of a profile.
pub enum Seen {
    Card(Box<PublicCard>),
    /// The visitor blocked this person: only the name as it was then.
    Blocked {
        block_id: u64,
        name: String,
    },
    /// The same as an address nobody has.
    Nothing,
}

/// The one answer behind `/u/`, the permanent address and former handles.
pub async fn seen_by(user: &User, profile: &Profile, visitor: Option<u64>) -> laravel::Result<Seen> {
    // The visitor's own block is asked first, so that a block in return changes nothing.
    if let Some(visitor) = visitor.filter(|visitor| *visitor != user.id)
        && let Some(block) = blocking::blocked_by(visitor, user.id).await?
    {
        return Ok(Seen::Blocked {
            block_id: block.id,
            name: block.label,
        });
    }

    Ok(match card_for(user, profile, visitor).await? {
        Some(card) => Seen::Card(Box::new(card)),
        None => Seen::Nothing,
    })
}

/// What a visitor finds behind `handle`, with whose it is, or `None` when there is nothing
/// to show them.
pub async fn seen_at(handle: &str, visitor: Option<u64>) -> laravel::Result<Option<(Seen, u64)>> {
    let Some(profile) = Profile::first_where(Profile::handle.eq(handle)).await? else {
        return Ok(None);
    };
    Ok(match seen(&profile, visitor).await? {
        Seen::Nothing => None,
        seen => Some((seen, profile.user_id)),
    })
}

/// [`seen_by`] for a profile whose owner is not at hand.
pub async fn seen(profile: &Profile, visitor: Option<u64>) -> laravel::Result<Seen> {
    seen_by(&User::find_or_fail(profile.user_id).await?, profile, visitor).await
}

/// The parts of their own card that the owner keeps to themselves, by the key of the part.
pub async fn closed_parts(user: u64) -> laravel::Result<Vec<&'static str>> {
    let Some(profile) = find(user).await? else {
        return Ok(Vec::new());
    };

    Ok(ProfilePart::ALL
        .into_iter()
        .zip(stored(&profile))
        .filter(|(_, audience)| *audience == Audience::OnlyMe.as_str())
        .map(|(part, _)| part.key())
        .collect())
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
