//! Friendships: one row per pair, whoever asked. Requests, settings and lists build on it.
//! Nothing here sends mail; other modules listen for the events.

pub mod introductions;
pub mod list;
pub mod requests;
pub mod settings;
pub mod together;

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::time::civil::Date;
use serde::Serialize;

use crate::domain::notifications::{self, About};
use crate::domain::posts::coauthors;
use crate::domain::privacy::profile::may_see_card;
use crate::domain::privacy::{policy, scope};
use crate::domain::shared::{self, Source};
use crate::domain::{circles, follows, invitations, starter_sets};
use crate::events::{FriendshipEnded, FriendshipEstablished};
use crate::models::{
    AVATAR_PATH, FriendRequest, Friendship, FriendshipSource, Profile, RelationshipPref, RequestStatus, User,
};

/// Smaller id first, as every row about a pair is stored.
pub fn pair(one: u64, other: u64) -> (u64, u64) {
    (one.min(other), one.max(other))
}

pub async fn find(one: u64, other: u64) -> laravel::Result<Option<Friendship>> {
    let (min, max) = pair(one, other);

    Friendship::query()
        .filter(Friendship::min_user_id.eq(min) & Friendship::max_user_id.eq(max))
        .first()
        .await
}

pub async fn are_friends(one: u64, other: u64) -> laravel::Result<bool> {
    Ok(find(one, other).await?.is_some())
}

/// Rows whose `column` holds a friend of somebody `those` matches.
pub fn friends_of(column: &str, those: impl Fn(&str) -> Condition) -> Condition {
    let side = |known: &str, other: &str| {
        db::table("friendships")
            .select([other])
            .filter(those(&format!("friendships.{known}")))
    };

    col(column).is_in(side("min_user_id", "max_user_id")) | col(column).is_in(side("max_user_id", "min_user_id"))
}

/// Rows whose `column` holds a friend of `user`.
pub fn ids_condition(column: &str, user: u64) -> Condition {
    friends_of(column, |known| col(known).eq(user))
}

/// Rows whose `column` holds somebody whose profile card `viewer` may see. Everything about
/// other people is narrowed by this before it is counted, sorted or paginated.
pub fn shown_to(column: &str, viewer: u64) -> Condition {
    col(column).is_in(
        db::table("profiles")
            .select(["user_id"])
            .filter(scope::readable_profiles(Some(viewer))),
    )
}

/// How many friends the two share, of those `viewer` may see.
pub async fn mutual_count(viewer: u64, other: u64) -> laravel::Result<u64> {
    User::query()
        .filter(ids_condition("users.id", viewer) & ids_condition("users.id", other))
        .filter(shown_to("users.id", viewer))
        .count()
        .await
}

/// The same number as it may be told: none where `other` keeps the friend list from the
/// reader, or it would say whether the reader's friends are on it.
pub async fn told_mutual_count(viewer: u64, other: u64) -> laravel::Result<u64> {
    if !policy::may_see_friend_list(other, Some(viewer)).await? {
        return Ok(0);
    }

    mutual_count(viewer, other).await
}

pub async fn pref(owner: u64, other: u64) -> laravel::Result<Option<RelationshipPref>> {
    RelationshipPref::query()
        .filter(RelationshipPref::owner_id.eq(owner) & RelationshipPref::other_id.eq(other))
        .first()
        .await
}

/// The owner's row about somebody, stored if there is none yet.
pub async fn pref_row(owner: u64, other: u64) -> laravel::Result<RelationshipPref> {
    RelationshipPref::first_or_create(
        RelationshipPref::owner_id.eq(owner) & RelationshipPref::other_id.eq(other),
        create!(RelationshipPref {
            owner_id: owner,
            other_id: other,
        }),
    )
    .await
}

/// Whether `owner` pinned this friend as a close one.
pub async fn is_close(owner: u64, friend: u64) -> laravel::Result<bool> {
    Ok(pref(owner, friend).await?.is_some_and(|pref| pref.pinned))
}

/// The ids of the friends `owner` pinned, for the "close friends" audience.
pub async fn close_ids(owner: u64) -> laravel::Result<Vec<u64>> {
    flagged(owner, RelationshipPref::pinned.eq(true)).await
}

/// The ids of the friends whose posts `owner` does not want in the feed.
pub async fn muted_ids(owner: u64) -> laravel::Result<Vec<u64>> {
    flagged(owner, RelationshipPref::posts_muted.eq(true)).await
}

async fn flagged(owner: u64, flag: Condition) -> laravel::Result<Vec<u64>> {
    let rows = RelationshipPref::query()
        .filter(RelationshipPref::owner_id.eq(owner))
        .filter(flag)
        .filter(ids_condition("relationship_prefs.other_id", owner))
        .get()
        .await?;

    Ok(rows.iter().map(|row| row.other_id).collect())
}

/// Makes the two friends, once. Call inside the transaction that decided it.
pub(crate) async fn befriend(one: u64, other: u64, source: FriendshipSource) -> laravel::Result<()> {
    if are_friends(one, other).await? {
        return Ok(());
    }
    let (min, max) = pair(one, other);
    create!(Friendship {
        min_user_id: min,
        max_user_id: max,
        source: source,
    })
    .await?;
    for (owner, about) in [(one, other), (other, one)] {
        if let Some(mut row) = pref(owner, about).await? {
            update!(row { hide_suggestion: false }).await?;
        }
    }
    // Nothing left to introduce them into.
    introductions::cancel_between(one, other).await?;
    circles::on_friendship_started(one, other).await?;

    shared::changed(Source::Graph).await?;
    FriendshipEstablished {
        first: min,
        second: max,
    }
    .dispatch()
    .await
}

/// Ends the friendship, if there is one, with what only a friendship gave. The private name
/// and note stay with their authors.
pub(crate) async fn end(one: u64, other: u64) -> laravel::Result<bool> {
    let Some(friendship) = find(one, other).await? else {
        return Ok(false);
    };
    friendship.delete().await?;
    for (owner, about) in [(one, other), (other, one)] {
        if let Some(mut row) = pref(owner, about).await? {
            update!(row {
                pinned: false,
                posts_muted: false,
                remind_on: None::<Date>,
                reconnect_after: None::<Date>,
            })
            .await?;
        }
    }
    introductions::cancel_of(one, other).await?;
    circles::on_friendship_ended(one, other).await?;
    follows::on_friendship_ended(one, other).await?;
    coauthors::on_friendship_ended(one, other).await?;
    let (first, second) = pair(one, other);
    FriendshipEnded { first, second }.dispatch().await?;

    shared::changed(Source::Graph).await?;
    Ok(true)
}

/// What a block ends between two people: the friendship and whatever waits between them. A
/// waiting request is cancelled, not refused, so it counts against nobody.
pub async fn sever(one: u64, other: u64) -> laravel::Result<()> {
    end(one, other).await?;
    follows::sever(one, other).await?;
    starter_sets::sever(one, other).await?;
    invitations::sever(one, other).await?;
    introductions::cancel_of(one, other).await?;
    introductions::cancel_between(one, other).await?;
    let (min, max) = pair(one, other);
    let pending = FriendRequest::query()
        .filter(FriendRequest::min_user_id.eq(min) & FriendRequest::max_user_id.eq(max))
        .filter(FriendRequest::status.eq(RequestStatus::Pending))
        .first()
        .await?;
    if let Some(mut request) = pending {
        update!(request {
            status: RequestStatus::Cancelled,
            snoozed_until: None::<Date>,
            decided_at: Some(laravel::now().timestamp()),
        })
        .await?;
        notifications::source_removed(About::FriendRequest(request.id)).await?;
    }

    shared::changed(Source::Graph).await?;
    Ok(())
}

/// Somebody as a list shows them. The photo only if the viewer may see their card.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonSummary {
    pub id: u64,
    pub name: String,
    pub handle: String,
    pub avatar_url: Option<String>,
}

/// Those of `ids` that still exist, in the same order. Who may be listed at all is decided by
/// the query that found the ids.
pub async fn summaries(viewer: u64, ids: &[u64]) -> laravel::Result<Vec<PersonSummary>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let users = User::query().filter(User::id.is_in(ids.to_vec())).get().await?;
    let profiles = Profile::query()
        .filter(Profile::user_id.is_in(ids.to_vec()))
        .get()
        .await?;
    let mut found = Vec::new();
    for id in ids {
        let (Some(user), Some(profile)) = (
            users.iter().find(|user| user.id == *id),
            profiles.iter().find(|profile| profile.user_id == *id),
        ) else {
            continue;
        };
        let avatar_url = match &user.avatar {
            Some(path) if may_see_card(user, Some(viewer)).await? => Some(format!("{AVATAR_PATH}/{path}")),
            _ => None,
        };
        found.push(PersonSummary {
            id: user.id,
            name: user.name.clone(),
            handle: profile.handle.clone(),
            avatar_url,
        });
    }

    Ok(found)
}

pub async fn summary(viewer: u64, id: u64) -> laravel::Result<Option<PersonSummary>> {
    Ok(summaries(viewer, &[id]).await?.pop())
}

/// A page of a list, with the addresses of its neighbours.
#[derive(Debug, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u64,
    pub previous: Option<String>,
    pub next: Option<String>,
}
