//! Who follows whom among the demo accounts, in every state, and a few starter sets. Rows are
//! written directly: seeding sends no mail and dispatches nothing.

use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use crate::domain::follows;
use crate::domain::friends::requests;
use crate::domain::onboarding;
use crate::models::{Follow, FollowPolicy, FollowStatus, FriendSettings, StarterSet, StarterSetAuthor, User};

use super::Demo;

use FollowPolicy::{Approval, Nobody, Open};
use FollowStatus::{Active, Declined, Pending};

/// The follow switches of the ten: policy, friends without approval, bulk invitations.
const SETTINGS: [(FollowPolicy, bool, bool); 10] = [
    (Approval, true, false),
    (Open, false, true),
    (Open, false, false),
    (Approval, true, false),
    (Approval, false, false),
    (Open, false, true),
    (Approval, true, false),
    (Open, false, false),
    (Open, false, false),
    (Nobody, false, false),
];

struct Seeded {
    follower: usize,
    followed: usize,
    status: FollowStatus,
    days_ago: i64,
    by_friendship: bool,
    /// Paused, for so many more days or until resumed by hand.
    paused: Option<Option<i64>>,
    hide_reposts: bool,
    originals_only: bool,
    one_topic: bool,
}

macro_rules! follow {
    ($follower:literal -> $followed:literal, $status:expr, $ago:literal $(, $field:ident: $value:expr)*) => {{
        #[allow(unused_mut)]
        let mut seeded = Seeded {
            follower: $follower,
            followed: $followed,
            status: $status,
            days_ago: $ago,
            by_friendship: false,
            paused: None,
            hide_reposts: false,
            originals_only: false,
            one_topic: false,
        };
        $(seeded.$field = $value;)*
        seeded
    }};
}

/// None of the blocked or quieted pairs.
fn seeded() -> Vec<Seeded> {
    vec![
        follow!(1 -> 2, Active, 320, hide_reposts: true, one_topic: true),
        follow!(1 -> 4, Active, 210, paused: Some(Some(14))),
        follow!(1 -> 9, Active, 11, originals_only: true),
        follow!(1 -> 5, Pending, 2),
        follow!(2 -> 1, Active, 300, one_topic: true),
        follow!(2 -> 3, Active, 150),
        follow!(3 -> 1, Active, 90, by_friendship: true),
        follow!(3 -> 2, Active, 60),
        follow!(3 -> 9, Active, 35),
        follow!(4 -> 1, Active, 400),
        follow!(4 -> 2, Active, 55, paused: Some(None)),
        follow!(5 -> 1, Active, 20),
        follow!(5 -> 9, Active, 8),
        follow!(6 -> 1, Pending, 3),
        follow!(6 -> 9, Active, 70),
        follow!(7 -> 1, Declined, 12),
        follow!(8 -> 3, Active, 25),
        follow!(8 -> 9, Active, 5),
        follow!(9 -> 1, Active, 44),
        follow!(10 -> 2, Active, 130),
    ]
}

/// Curator, name, description and authors.
type Set = (usize, &'static str, &'static str, &'static [usize]);

const SETS: [Set; 5] = [
    (
        1,
        "Early light",
        "People whose pictures and walks I wait for.",
        &[4, 9, 2],
    ),
    (2, "Weekend makers", "Bakers, builders and sketchers.", &[1, 3]),
    (4, "Up the hill", "For trail runners who like a long view.", &[1, 2]),
    (
        9,
        "Harbour voices",
        "Sailing, flying and the sea around us.",
        &[1, 3, 5],
    ),
    (6, "Old towns", "Maps, staircases and history.", &[3, 9]),
];

fn ago(days: i64) -> Timestamp {
    laravel::now().timestamp() - (days * 24).hours()
}

/// Running it again keeps the same rows.
pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for number in 1..=demos.len() {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            return Ok(());
        };
        ids.push(user.id);
    }
    let id = |number: usize| ids[number - 1];

    for (number, (policy, friends, invites)) in (1_usize..).zip(SETTINGS) {
        if let Some(mut settings) = FriendSettings::first_where(FriendSettings::user_id.eq(id(number))).await? {
            update!(settings {
                follow_policy: policy,
                friends_may_follow: friends,
                follow_invites: invites,
            })
            .await?;
        }
    }

    for seeded in seeded() {
        let (follower, followed) = (id(seeded.follower), id(seeded.followed));
        if follows::find(follower, followed).await?.is_some() {
            continue;
        }
        let topics: Vec<String> = if seeded.one_topic {
            onboarding::offered_interests().into_iter().take(1).collect()
        } else {
            Vec::new()
        };
        let paused_until = match seeded.paused {
            Some(Some(days)) => Some(requests::today().checked_add(days.days())?),
            _ => None,
        };
        let mut follow = create!(Follow {
            follower_id: follower,
            followed_id: followed,
            status: seeded.status,
            by_friendship: seeded.by_friendship,
            started_at: (seeded.status == Active).then(|| ago(seeded.days_ago)),
            paused: seeded.paused.is_some(),
            paused_until: paused_until,
            hide_reposts: seeded.hide_reposts,
            originals_only: seeded.originals_only,
            topics: serde_json::to_string(&topics)?,
            cooldown_until: (seeded.status == Declined).then(|| ago(seeded.days_ago - 30)),
        })
        .await?;
        update!(follow {
            created_at: ago(seeded.days_ago)
        })
        .await?;
    }

    for (curator, name, description, authors) in SETS {
        let curator = id(curator);
        let existing = StarterSet::query().filter(StarterSet::curator_id.eq(curator) & StarterSet::name.eq(name));
        if existing.first().await?.is_some() {
            continue;
        }
        let set = create!(StarterSet {
            curator_id: curator,
            name: name,
            description: description,
        })
        .await?;
        for author in authors {
            create!(StarterSetAuthor {
                starter_set_id: set.id,
                author_id: id(*author),
            })
            .await?;
        }
    }

    Ok(())
}
