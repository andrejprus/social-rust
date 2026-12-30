use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{FollowPolicy, User};

/// How two people came to be friends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum FriendshipSource {
    Profile,
    MutualFriends,
    Introduction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    Pending,
    Accepted,
    Declined,
    Cancelled,
    Expired,
}

/// Who may ask somebody to be friends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WhoCanRequest {
    #[default]
    Members,
    FriendsOfFriends,
    Nobody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum IntroductionStatus {
    Open,
    Accepted,
    /// One refusal ends it; neither the other person nor the introducer is told.
    Declined,
    Cancelled,
}

/// Two friends of `introducer` put in touch; nothing happens until both agree.
#[model]
pub struct Introduction {
    pub id: u64,
    pub introducer_id: u64,
    #[belongs_to]
    pub introducer: BelongsTo<User>,
    pub first_id: u64,
    #[belongs_to]
    pub first: BelongsTo<User>,
    pub second_id: u64,
    #[belongs_to]
    pub second: BelongsTo<User>,
    pub first_answer: Option<bool>,
    pub second_answer: Option<bool>,
    pub status: IntroductionStatus,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Two friends, stored once with the smaller id first.
#[model]
pub struct Friendship {
    pub id: u64,
    pub min_user_id: u64,
    #[belongs_to]
    pub min_user: BelongsTo<User>,
    pub max_user_id: u64,
    #[belongs_to]
    pub max_user: BelongsTo<User>,
    pub source: FriendshipSource,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The one request of a pair; whoever asks next writes over it.
#[model]
pub struct FriendRequest {
    pub id: u64,
    pub min_user_id: u64,
    #[belongs_to]
    pub min_user: BelongsTo<User>,
    pub max_user_id: u64,
    #[belongs_to]
    pub max_user: BelongsTo<User>,
    pub requester_id: u64,
    #[belongs_to]
    pub requester: BelongsTo<User>,
    pub recipient_id: u64,
    #[belongs_to]
    pub recipient: BelongsTo<User>,
    pub status: RequestStatus,
    pub intro: Option<String>,
    pub sent_at: Timestamp,
    pub expires_at: Timestamp,
    pub decided_at: Option<Timestamp>,
    /// The recipient decides later: out of the incoming list until this day.
    pub snoozed_until: Option<Date>,
    /// The requester may not ask again before this.
    pub cooldown_until: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// An account without a row has the defaults.
#[model]
pub struct FriendSettings {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub who_can_request: WhoCanRequest,
    #[default]
    pub requests_paused: bool,
    /// Friends may pass the address of the profile on.
    #[default]
    pub contact_sharing: bool,
    #[default]
    pub follow_policy: FollowPolicy,
    /// Friends follow at once, whatever the policy.
    #[default]
    pub friends_may_follow: bool,
    /// Others may send invitations to follow them in bulk.
    #[default]
    pub follow_invites: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What `owner` privately keeps about `other`.
#[model]
pub struct RelationshipPref {
    pub id: u64,
    pub owner_id: u64,
    #[belongs_to]
    pub owner: BelongsTo<User>,
    pub other_id: u64,
    #[belongs_to]
    pub other: BelongsTo<User>,
    pub alias: Option<String>,
    pub note: Option<String>,
    #[default]
    pub pinned: bool,
    #[default]
    pub posts_muted: bool,
    pub remind_on: Option<Date>,
    /// Until then the friend is not offered for writing to again.
    pub reconnect_after: Option<Date>,
    #[default]
    pub hide_anniversary: bool,
    #[default]
    pub refuses_requests: bool,
    #[default]
    pub hide_suggestion: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Friendship)]
pub struct FriendshipFactory;

impl FriendshipFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Friendship> {
        create!(Friendship {
            min_user: User::factory(),
            max_user: User::factory(),
            source: FriendshipSource::Profile,
        })
    }
}

#[factory(FriendRequest)]
pub struct FriendRequestFactory;

/// A pending request from the smaller id, unless a state or the caller says otherwise.
impl FriendRequestFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FriendRequest> {
        create!(FriendRequest {
            min_user: User::factory(),
            max_user: User::factory(),
            requester: User::factory(),
            recipient: User::factory(),
            status: RequestStatus::Pending,
            intro: Some("We met at the photo walk.".to_owned()),
            sent_at: laravel::now(),
            expires_at: laravel::now() + (90 * 24).hours(),
        })
    }

    pub fn declined(self) -> Self {
        self.state(|request, _| {
            request
                .status(RequestStatus::Declined)
                .decided_at(laravel::now())
                .cooldown_until(laravel::now() + (30 * 24).hours())
        })
    }

    pub fn expired(self) -> Self {
        self.state(|request, _| {
            request
                .sent_at(laravel::now() - (91 * 24).hours())
                .expires_at(laravel::now() - 24.hours())
        })
    }

    pub fn cancelled(self) -> Self {
        self.state(|request, _| request.status(RequestStatus::Cancelled).decided_at(laravel::now()))
    }
}

#[factory(FriendSettings)]
pub struct FriendSettingsFactory;

impl FriendSettingsFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<FriendSettings> {
        create!(FriendSettings {
            user: User::factory(),
            who_can_request: WhoCanRequest::Members,
            requests_paused: false,
            contact_sharing: false,
        })
    }

    pub fn paused(self) -> Self {
        self.state(|settings, _| settings.requests_paused(true))
    }

    pub fn mutual_only(self) -> Self {
        self.state(|settings, _| settings.who_can_request(WhoCanRequest::FriendsOfFriends))
    }
}

#[factory(RelationshipPref)]
pub struct RelationshipPrefFactory;

impl RelationshipPrefFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<RelationshipPref> {
        create!(RelationshipPref {
            owner: User::factory(),
            other: User::factory(),
        })
    }
}

#[factory(Introduction)]
pub struct IntroductionFactory;

impl IntroductionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Introduction> {
        create!(Introduction {
            introducer: User::factory(),
            first: User::factory(),
            second: User::factory(),
            status: IntroductionStatus::Open,
            expires_at: laravel::now() + (30 * 24).hours(),
        })
    }

    pub fn refused(self) -> Self {
        self.state(|introduction, _| introduction.first_answer(false).status(IntroductionStatus::Declined))
    }

    pub fn expired(self) -> Self {
        self.state(|introduction, _| introduction.expires_at(laravel::now() - 24.hours()))
    }
}
