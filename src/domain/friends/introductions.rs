//! Introducing two friends to each other. Both have to agree before anything happens, and a
//! refusal is told to nobody.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::{PersonSummary, are_friends, befriend, pair, summary};
use crate::config::friends::FriendsConfig;
use crate::domain::notifications::{self, About, Event, Kind};
use crate::domain::privacy::policy;
use crate::domain::privacy::profile::may_see_card;
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, blocking};
use crate::models::{
    FriendRequest, FriendshipSource, Introduction, IntroductionStatus, RequestStatus, User, WhoCanRequest,
};

const PER_HOUR: u32 = 20;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn is_open(row: &Introduction) -> bool {
    row.status == IntroductionStatus::Open && row.expires_at > now()
}

async fn of_pair(one: u64, other: u64) -> laravel::Result<Option<Introduction>> {
    let (first, second) = pair(one, other);

    Introduction::query()
        .filter(Introduction::first_id.eq(first) & Introduction::second_id.eq(second))
        .first()
        .await
}

async fn available(user: u64) -> laravel::Result<bool> {
    Ok(User::find(user).await?.is_some_and(|user| accounts::is_visible(&user)))
}

/// An introduction names each of the two to the other, so both must be allowed to see the
/// other's card already, as for a request.
async fn acquainted(one: u64, other: u64) -> laravel::Result<bool> {
    for (owner, viewer) in [(one, other), (other, one)] {
        let Some(user) = User::find(owner).await? else {
            return Ok(false);
        };
        if !may_see_card(&user, Some(viewer)).await? {
            return Ok(false);
        }
    }

    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Introduced {
    Done,
    /// Both must be different friends of the introducer.
    NotFriends,
    AlreadyFriends,
    /// Blocked, refused, paused or declined not long ago: one answer for all.
    Unavailable,
}

/// Whether `one` would hear from `other` at all: the same switches as for a request.
async fn open_to(one: u64, other: u64) -> laravel::Result<bool> {
    let refused = super::pref(one, other).await?.is_some_and(|pref| pref.refuses_requests);

    let switches = super::settings::of(one).await?;

    Ok(!refused && !switches.requests_paused && switches.who_can_request != WhoCanRequest::Nobody)
}

/// Tells the two that they are asked, once for this asking.
async fn asked(row: &Introduction) -> laravel::Result<()> {
    for user in [row.first_id, row.second_id] {
        let key = format!("introduction:{}:{}", row.id, row.expires_at.as_millisecond());
        let event = Event::new(user, Kind::Introduction, key, About::Introduction(row.id))
            .by(row.introducer_id)
            .until(row.expires_at);
        notifications::record(event).await?;
    }

    Ok(())
}

pub async fn introduce(introducer: u64, one: u64, other: u64) -> laravel::Result<Introduced> {
    shared::then_changed(Source::Graph, async {
        if one == other || !are_friends(introducer, one).await? || !are_friends(introducer, other).await? {
            return Ok(Introduced::NotFriends);
        }
        if are_friends(one, other).await? {
            // Said only to somebody who could read it off a friend list anyway.
            let shown = policy::may_see_friend_list(one, Some(introducer)).await?
                || policy::may_see_friend_list(other, Some(introducer)).await?;
            return Ok(if shown {
                Introduced::AlreadyFriends
            } else {
                Introduced::Unavailable
            });
        }
        let allowed = available(one).await?
            && available(other).await?
            && acquainted(one, other).await?
            && blocking::request_allowed(one, other).await?
            && open_to(one, other).await?
            && open_to(other, one).await?;
        if !allowed {
            return Ok(Introduced::Unavailable);
        }
        let limit = Limit::per(PER_HOUR, 60.minutes());
        if rate_limit::attempt(&format!("introductions:{introducer}"), limit)
            .await?
            .is_err()
        {
            return Ok(Introduced::Unavailable);
        }
        let days = laravel::config().section::<FriendsConfig>().introduction_days;
        let cooldown = laravel::config().section::<FriendsConfig>().cooldown_days;
        let expires = now() + (i64::from(days) * 24).hours();
        let pause = (i64::from(cooldown) * 24).hours();
        let written = db::transaction(async |_| {
            let (first, second) = pair(one, other);
            match of_pair(one, other).await? {
                // Already on its way.
                Some(row) if is_open(&row) => Ok(Introduced::Done),
                Some(row) if row.status == IntroductionStatus::Declined && row.updated_at + pause > now() => {
                    Ok(Introduced::Unavailable)
                }
                Some(mut row) => {
                    update!(row {
                        introducer_id: introducer,
                        first_answer: None::<bool>,
                        second_answer: None::<bool>,
                        status: IntroductionStatus::Open,
                        expires_at: expires,
                    })
                    .await?;
                    asked(&row).await?;

                    Ok(Introduced::Done)
                }
                None => {
                    let row = create!(Introduction {
                        introducer_id: introducer,
                        first_id: first,
                        second_id: second,
                        status: IntroductionStatus::Open,
                        expires_at: expires,
                    })
                    .await?;
                    asked(&row).await?;

                    Ok(Introduced::Done)
                }
            }
        })
        .await;

        match written {
            Err(error) if db::is_unique_violation(&error) => Ok(Introduced::Done),
            other => other,
        }
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answered {
    Done,
    /// Not an introduction of this person.
    NotFound,
    /// Over: answered by a refusal, withdrawn or expired.
    Gone,
}

/// One of the two says yes or no. The friendship starts with the second yes.
pub async fn answer(user: u64, id: u64, yes: bool) -> laravel::Result<Answered> {
    shared::then_changed(Source::Graph, async {
        db::transaction(async |_| {
            let row = Introduction::query()
                .filter(Introduction::id.eq(id))
                .filter(col("introductions.first_id").eq(user) | col("introductions.second_id").eq(user))
                .first()
                .await?;
            let Some(mut row) = row else {
                return Ok(Answered::NotFound);
            };
            let first = row.first_id == user;
            let mine = if first { row.first_answer } else { row.second_answer };
            // Sent twice.
            if mine == Some(yes) {
                return Ok(Answered::Done);
            }
            if !is_open(&row) {
                return Ok(Answered::Gone);
            }
            let other = if first { row.second_id } else { row.first_id };
            let theirs = if first { row.second_answer } else { row.first_answer };
            if first {
                update!(row {
                    first_answer: Some(yes)
                })
                .await?;
            } else {
                update!(row {
                    second_answer: Some(yes)
                })
                .await?;
            }
            if !yes {
                update!(row {
                    status: IntroductionStatus::Declined
                })
                .await?;
                notifications::source_removed(About::Introduction(row.id)).await?;
                return Ok(Answered::Done);
            }
            if theirs != Some(true) {
                return Ok(Answered::Done);
            }
            if !available(user).await? || !available(other).await? || blocking::between(user, other).await? {
                update!(row {
                    status: IntroductionStatus::Cancelled
                })
                .await?;
                notifications::source_removed(About::Introduction(row.id)).await?;
                return Ok(Answered::Gone);
            }
            update!(row {
                status: IntroductionStatus::Accepted
            })
            .await?;
            settle_request(user, other).await?;
            befriend(user, other, FriendshipSource::Introduction).await?;
            // The one who said yes first learns that it has come about.
            let key = format!("friends:introduction:{}", row.id);
            let event = Event::new(other, Kind::FriendAccepted, key, About::Person(user)).by(user);
            notifications::record(event).await?;

            Ok(Answered::Done)
        })
        .await
    })
    .await
}

/// A request still waiting between two who just became friends is answered by that.
async fn settle_request(one: u64, other: u64) -> laravel::Result<()> {
    let (min, max) = pair(one, other);
    let waiting = FriendRequest::query()
        .filter(FriendRequest::min_user_id.eq(min) & FriendRequest::max_user_id.eq(max))
        .filter(col("friend_requests.status").eq("pending"))
        .get()
        .await?;
    for request in waiting.into_iter() {
        notifications::source_removed(About::FriendRequest(request.id)).await?;
    }
    update!(
        FriendRequest::query()
            .filter(FriendRequest::min_user_id.eq(min) & FriendRequest::max_user_id.eq(max))
            .filter(col("friend_requests.status").eq("pending")) {
            status: RequestStatus::Accepted,
            decided_at: Some(now()),
        }
    )
    .await?;

    Ok(())
}

/// Ends what `one` introduced `other` into, and the other way round: the friendship it rested
/// on is gone.
pub(super) async fn cancel_of(one: u64, other: u64) -> laravel::Result<()> {
    let involves = |who: u64| col("introductions.first_id").eq(who) | col("introductions.second_id").eq(who);
    let rows = Introduction::query()
        .filter(col("introductions.status").eq("open"))
        .filter(
            (col("introductions.introducer_id").eq(one) & involves(other))
                | (col("introductions.introducer_id").eq(other) & involves(one)),
        )
        .get()
        .await?;

    cancel(rows.into_iter()).await
}

/// Ends an introduction of the two to each other.
pub(super) async fn cancel_between(one: u64, other: u64) -> laravel::Result<()> {
    let (first, second) = pair(one, other);
    let rows = Introduction::query()
        .filter(Introduction::first_id.eq(first) & Introduction::second_id.eq(second))
        .filter(col("introductions.status").eq("open"))
        .get()
        .await?;

    cancel(rows.into_iter()).await
}

async fn cancel(rows: impl Iterator<Item = Introduction>) -> laravel::Result<()> {
    for mut row in rows {
        update!(row {
            status: IntroductionStatus::Cancelled
        })
        .await?;
        notifications::source_removed(About::Introduction(row.id)).await?;
    }

    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub id: u64,
    pub introducer: PersonSummary,
    pub other: PersonSummary,
    pub expires_at: Timestamp,
    /// The reader agreed already; the other person has not answered.
    pub agreed: bool,
}

/// The introductions of `user` that still wait. Somebody blocked, quieted or hidden is left out.
pub async fn waiting(user: u64) -> laravel::Result<Vec<Waiting>> {
    let rows = Introduction::query()
        .filter(col("introductions.status").eq("open"))
        .filter(col("introductions.expires_at").gt(now()))
        .filter(col("introductions.first_id").eq(user) | col("introductions.second_id").eq(user))
        .order_by(Introduction::id.desc())
        .get()
        .await?;
    let mut found = Vec::new();
    for row in rows.iter() {
        let first = row.first_id == user;
        let other = if first { row.second_id } else { row.first_id };
        let mine = if first { row.first_answer } else { row.second_answer };
        let mut heard = acquainted(row.first_id, row.second_id).await?;
        for person in [row.introducer_id, other] {
            heard = heard
                && available(person).await?
                && !blocking::between(user, person).await?
                && !blocking::quieted(user, person).await?;
        }
        if !heard {
            continue;
        }
        let (Some(introducer), Some(other)) = (summary(user, row.introducer_id).await?, summary(user, other).await?)
        else {
            continue;
        };
        found.push(Waiting {
            id: row.id,
            introducer,
            other,
            expires_at: row.expires_at,
            agreed: mine == Some(true),
        });
    }

    Ok(found)
}
