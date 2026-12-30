//! Friendships, requests in every state, switches and private notes among the demo accounts.
//! Rows are written directly: seeding sends no mail and dispatches nothing.

use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

use crate::domain::friends::{self, pair, requests};
use crate::models::{
    FriendRequest, FriendSettings, Friendship, FriendshipSource, Introduction, IntroductionStatus, RelationshipPref,
    RequestStatus, User, WhoCanRequest,
};

use super::{Demo, ensure_not_production};

use FriendshipSource::{Introduction as Introduced, MutualFriends, Profile};
use RequestStatus::{Cancelled, Declined, Expired, Pending};

/// Who is friends with whom, how it started and how many days ago. None of the blocked pairs.
const FRIENDSHIPS: [(usize, usize, FriendshipSource, i64); 13] = [
    (1, 2, Profile, 900),
    (1, 3, MutualFriends, 365),
    (1, 4, Profile, 610),
    (1, 10, Introduced, 45),
    (2, 3, Profile, 720),
    (2, 5, MutualFriends, 300),
    (2, 10, Profile, 180),
    (3, 4, Introduced, 95),
    (4, 5, Profile, 1100),
    (5, 7, MutualFriends, 30),
    (6, 7, Profile, 500),
    (6, 8, Introduced, 210),
    (8, 9, Profile, 12),
];

struct Request {
    from: usize,
    to: usize,
    status: RequestStatus,
    days_ago: i64,
    /// Days ahead until which the recipient put it off.
    later: Option<i64>,
    intro: &'static str,
}

macro_rules! request {
    ($from:literal -> $to:literal, $status:expr, $ago:literal, $later:expr, $intro:literal) => {
        Request {
            from: $from,
            to: $to,
            status: $status,
            days_ago: $ago,
            later: $later,
            intro: $intro,
        }
    };
}

#[rustfmt::skip]
const REQUESTS: [Request; 10] = [
    request!(5 -> 1, Pending, 2, None, "We both photograph the harbour at sunrise. Shall we compare notes?"),
    request!(1 -> 6, Pending, 1, None, "Your talk on old city maps was wonderful."),
    request!(7 -> 1, Pending, 6, Some(14), "I am organising a charity print sale and thought of you."),
    request!(1 -> 8, Declined, 10, None, "Saw your drum videos, great timing."),
    request!(9 -> 1, Expired, 100, None, "Fancy a sailing morning some time?"),
    request!(2 -> 4, Cancelled, 20, None, "Liam here, from the running group."),
    request!(5 -> 6, Pending, 3, None, "I drew the old town hall, you might enjoy it."),
    request!(3 -> 9, Pending, 5, None, "Your logbook sketches are lovely."),
    request!(10 -> 4, Pending, 4, None, "Could you recommend a quiet mountain trail?"),
    request!(4 -> 7, Pending, 8, Some(30), "Thank you for the help after the race."),
];

/// Who may ask each of the ten, whether requests are paused and whether friends may share them.
const SETTINGS: [(WhoCanRequest, bool, bool); 10] = [
    (WhoCanRequest::Members, false, true),
    (WhoCanRequest::Members, false, true),
    (WhoCanRequest::FriendsOfFriends, false, false),
    (WhoCanRequest::Members, false, true),
    (WhoCanRequest::Members, false, true),
    (WhoCanRequest::Members, false, false),
    (WhoCanRequest::FriendsOfFriends, false, true),
    (WhoCanRequest::Members, false, false),
    (WhoCanRequest::Members, true, true),
    (WhoCanRequest::Nobody, false, false),
];

/// Who introduced whom, the two answers so far and how it stands.
type Seeded = (usize, usize, usize, Option<bool>, Option<bool>, IntroductionStatus);

const INTRODUCTIONS: [Seeded; 4] = [
    (1, 2, 4, None, None, IntroductionStatus::Open),
    (5, 2, 7, Some(true), None, IntroductionStatus::Open),
    (1, 3, 4, Some(true), Some(true), IntroductionStatus::Accepted),
    (2, 3, 5, Some(false), None, IntroductionStatus::Declined),
];

struct Pref {
    owner: usize,
    other: usize,
    alias: &'static str,
    note: &'static str,
    /// Days from today; a past day is a reminder that is due.
    remind: i64,
    pinned: bool,
    muted: bool,
    hide_anniversary: bool,
    refuses: bool,
}

macro_rules! pref {
    ($owner:literal -> $other:literal, $alias:literal, $note:literal, $remind:literal,
     $pinned:literal, $muted:literal, $hidden:literal, $refuses:literal) => {
        Pref {
            owner: $owner,
            other: $other,
            alias: $alias,
            note: $note,
            remind: $remind,
            pinned: $pinned,
            muted: $muted,
            hide_anniversary: $hidden,
            refuses: $refuses,
        }
    };
}

#[rustfmt::skip]
const PREFS: [Pref; 7] = [
    pref!(1 -> 2, "Liam (sourdough)", "Owes me a starter jar.", -1, true, false, false, false),
    pref!(1 -> 3, "Liv", "Looking for a summer internship.", 21, true, false, false, false),
    pref!(1 -> 4, "Trail Noah", "Knows every path above the lake.", 40, false, true, true, false),
    pref!(1 -> 9, "Captain", "Asked twice about sailing; not this year.", 90, false, false, false, true),
    pref!(2 -> 1, "Emma photos", "Ask about the harbour series.", -3, true, false, false, false),
    pref!(5 -> 4, "Guide", "Lent me a headlamp.", 7, false, false, true, false),
    pref!(8 -> 1, "Camera person", "Keeps messaging about drums.", 60, false, false, false, true),
];

fn ago(days: i64) -> Timestamp {
    laravel::now().timestamp() - (days * 24).hours()
}

fn day(days: i64) -> laravel::Result<Date> {
    Ok(requests::today().checked_add(days.days())?)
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

    for (one, other, source, days) in FRIENDSHIPS {
        if friends::are_friends(id(one), id(other)).await? {
            continue;
        }
        let (min, max) = pair(id(one), id(other));
        let mut friendship = create!(Friendship {
            min_user_id: min,
            max_user_id: max,
            source: source,
        })
        .await?;
        update!(friendship { created_at: ago(days) }).await?;
    }

    for request in REQUESTS {
        let (from, to) = (id(request.from), id(request.to));
        let (min, max) = pair(from, to);
        let existing =
            FriendRequest::query().filter(FriendRequest::min_user_id.eq(min) & FriendRequest::max_user_id.eq(max));
        if existing.first().await?.is_some() {
            continue;
        }
        let sent = ago(request.days_ago);
        let decided = matches!(request.status, Declined | Cancelled).then(|| sent + 24.hours());
        create!(FriendRequest {
            min_user_id: min,
            max_user_id: max,
            requester_id: from,
            recipient_id: to,
            status: request.status,
            intro: Some(request.intro.to_owned()),
            sent_at: sent,
            expires_at: sent + (90 * 24).hours(),
            decided_at: decided,
            snoozed_until: request.later.map(day).transpose()?,
            cooldown_until: decided
                .filter(|_| request.status == Declined)
                .map(|at| at + (30 * 24).hours()),
        })
        .await?;
    }

    for (number, (who, paused, sharing)) in (1_usize..).zip(SETTINGS) {
        FriendSettings::first_or_create(
            FriendSettings::user_id.eq(id(number)),
            create!(FriendSettings {
                user_id: id(number),
                who_can_request: who,
                requests_paused: paused,
                contact_sharing: sharing,
            }),
        )
        .await?;
    }

    for (introducer, one, other, first_answer, second_answer, status) in INTRODUCTIONS {
        let (first, second) = pair(id(one), id(other));
        let existing =
            Introduction::query().filter(Introduction::first_id.eq(first) & Introduction::second_id.eq(second));
        if existing.first().await?.is_some() {
            continue;
        }
        create!(Introduction {
            introducer_id: id(introducer),
            first_id: first,
            second_id: second,
            first_answer: first_answer,
            second_answer: second_answer,
            status: status,
            expires_at: laravel::now().timestamp() + (30 * 24).hours(),
        })
        .await?;
    }

    for pref in PREFS {
        let (owner, other) = (id(pref.owner), id(pref.other));
        if friends::pref(owner, other).await?.is_some() {
            continue;
        }
        create!(RelationshipPref {
            owner_id: owner,
            other_id: other,
            alias: Some(pref.alias.to_owned()),
            note: Some(pref.note.to_owned()),
            pinned: pref.pinned,
            posts_muted: pref.muted,
            remind_on: Some(day(pref.remind)?),
            hide_anniversary: pref.hide_anniversary,
            refuses_requests: pref.refuses,
            hide_suggestion: pref.refuses,
        })
        .await?;
    }
    // One friend put off from "Get back in touch".
    if let Some(mut row) = friends::pref(id(5), id(4)).await?
        && row.reconnect_after.is_none()
    {
        update!(row {
            reconnect_after: Some(day(60)?)
        })
        .await?;
    }

    Ok(())
}

/// States the demo accounts rarely hold: a lapsed, a declined and a withdrawn request
/// between strangers, somebody with requests paused and somebody open to friends of friends.
#[seeder]
pub async fn friend_states() -> laravel::Result<()> {
    ensure_not_production(&laravel::config().app.env)?;

    let account = || create!(User::factory() { password: laravel::str::random(40) });
    for factory in [
        FriendRequest::factory().expired(),
        FriendRequest::factory().declined(),
        FriendRequest::factory().cancelled(),
    ] {
        let (one, other) = (account().await?.id, account().await?.id);
        factory
            .state(move |request, _| {
                let (min, max) = pair(one, other);
                request
                    .min_user_id(min)
                    .max_user_id(max)
                    .requester_id(one)
                    .recipient_id(other)
            })
            .create()
            .await?;
    }
    create!(FriendSettings::factory().paused() { user_id: account().await?.id }).await?;
    create!(FriendSettings::factory().mutual_only() { user_id: account().await?.id }).await?;

    Ok(())
}
