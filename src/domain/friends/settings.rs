//! What a person allows: who may ask them, who sees their friend list, whether friends may
//! pass their profile on, and whom they refused for good.

use laravel::db::{self, col};
use laravel::model::{create, update};
use serde::Serialize;

use super::{PersonSummary, summaries};
use crate::domain::{blocking, follows};
use crate::models::{FollowPolicy, FriendSettings, RelationshipPref, WhoCanRequest};

/// The switches of one account, with the defaults for one that never saved them.
#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Switches {
    pub who_can_request: WhoCanRequest,
    pub requests_paused: bool,
    pub contact_sharing: bool,
    pub follow_policy: FollowPolicy,
    pub friends_may_follow: bool,
    pub follow_invites: bool,
}

pub async fn of(user: u64) -> laravel::Result<Switches> {
    Ok(FriendSettings::first_where(FriendSettings::user_id.eq(user))
        .await?
        .map(|row| Switches {
            who_can_request: row.who_can_request,
            requests_paused: row.requests_paused,
            contact_sharing: row.contact_sharing,
            follow_policy: row.follow_policy,
            friends_may_follow: row.friends_may_follow,
            follow_invites: row.follow_invites,
        })
        .unwrap_or_default())
}

pub async fn save(user: u64, switches: Switches) -> laravel::Result<()> {
    let Switches {
        who_can_request,
        requests_paused,
        contact_sharing,
        follow_policy,
        friends_may_follow,
        follow_invites,
    } = switches;
    db::transaction(async |_| {
        match FriendSettings::first_where(FriendSettings::user_id.eq(user)).await? {
            Some(mut row) => {
                update!(row {
                    who_can_request: who_can_request,
                    requests_paused: requests_paused,
                    contact_sharing: contact_sharing,
                    follow_policy: follow_policy,
                    friends_may_follow: friends_may_follow,
                    follow_invites: follow_invites,
                })
                .await?;
            }
            None => {
                create!(FriendSettings {
                    user_id: user,
                    who_can_request: who_can_request,
                    requests_paused: requests_paused,
                    contact_sharing: contact_sharing,
                    follow_policy: follow_policy,
                    friends_may_follow: friends_may_follow,
                    follow_invites: follow_invites,
                })
                .await?;
            }
        }
        // Consent that was taken back ends what began because of it.
        if !friends_may_follow {
            follows::drop_friendship_follows(user, None).await?;
        }

        Ok(())
    })
    .await
}

/// The people the owner told not to ask again.
pub async fn refused(user: u64) -> laravel::Result<Vec<PersonSummary>> {
    let (blocked, blockers) = blocking::hidden_from(user);
    let rows = RelationshipPref::query()
        .filter(RelationshipPref::owner_id.eq(user) & RelationshipPref::refuses_requests.eq(true))
        .filter(
            col("relationship_prefs.other_id").is_in(
                db::table("users")
                    .select(["id"])
                    .filter(crate::domain::accounts::visible()),
            ),
        )
        // A block in either direction takes them off every list.
        .filter(!col("relationship_prefs.other_id").is_in(blocked))
        .filter(!col("relationship_prefs.other_id").is_in(blockers))
        .order_by(RelationshipPref::id.desc())
        .get()
        .await?;
    let ids: Vec<u64> = rows.iter().map(|row| row.other_id).collect();

    summaries(user, &ids).await
}

/// Lets somebody ask again. `false` if the owner never refused them.
pub async fn allow_again(user: u64, other: u64) -> laravel::Result<bool> {
    let Some(mut row) = super::pref(user, other).await? else {
        return Ok(false);
    };
    update!(row {
        refuses_requests: false
    })
    .await?;

    Ok(true)
}
