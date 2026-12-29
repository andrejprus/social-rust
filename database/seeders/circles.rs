//! Circles of the demo accounts: pinned, restricted, one that takes new friends and an empty
//! one, with a little history and one named in an audience rule. Rows are written directly.

use laravel::model::{create, update};

use crate::models::{
    Audience, AudienceListEntry, AudienceRule, Circle, CircleAction, CircleChange, CircleColor, CircleMember,
    CircleSymbol, User,
};

use super::Demo;

use CircleColor::{Amber, Blue, Green, Red, Teal, Violet};
use CircleSymbol::{Briefcase, Friends, Heart, Home, School, Star};

struct Seeded {
    owner: usize,
    name: &'static str,
    color: CircleColor,
    symbol: CircleSymbol,
    restricted: bool,
    dynamic: bool,
    pinned: bool,
    /// Friends of the owner.
    members: &'static [usize],
    /// Who was on it once.
    former: &'static [usize],
}

macro_rules! circle {
    ($owner:literal $name:literal, $color:expr, $symbol:expr, $restricted:literal, $dynamic:literal,
     $pinned:literal, $members:expr, $former:expr) => {
        Seeded {
            owner: $owner,
            name: $name,
            color: $color,
            symbol: $symbol,
            restricted: $restricted,
            dynamic: $dynamic,
            pinned: $pinned,
            members: &$members,
            former: &$former,
        }
    };
}

#[rustfmt::skip]
const CIRCLES: [Seeded; 14] = [
    circle!(1 "Family and old friends", Red, Heart, false, false, true, [3, 4], [2]),
    circle!(1 "Photo walks", Teal, Star, false, true, true, [2, 3], []),
    circle!(1 "Acquaintances", Amber, Friends, true, false, false, [10], []),
    circle!(1 "Book club", Violet, School, false, false, false, [], []),
    circle!(2 "Running group", Green, Star, false, false, true, [3, 5], [1]),
    circle!(2 "Work", Blue, Briefcase, false, false, false, [10], []),
    circle!(3 "Studio", Violet, School, false, false, true, [1, 2], []),
    circle!(4 "Trail partners", Green, Home, false, true, true, [1, 3], []),
    circle!(5 "Sketch meet", Teal, Star, false, false, false, [2, 4], []),
    circle!(6 "Chess club", Blue, School, false, false, false, [7, 8], []),
    circle!(7 "Ward colleagues", Red, Briefcase, false, false, true, [5, 6], []),
    circle!(8 "Band", Amber, Heart, false, false, false, [6, 9], []),
    circle!(9 "Crew", Blue, Home, false, false, true, [8], []),
    circle!(10 "Neighbours", Green, Home, false, false, false, [1, 2], []),
];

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

    for seeded in &CIRCLES {
        let owner = id(seeded.owner);
        let existing = Circle::query().filter(Circle::owner_id.eq(owner) & Circle::name.eq(seeded.name));
        if existing.first().await?.is_some() {
            continue;
        }
        let circle = create!(Circle {
            owner_id: owner,
            name: seeded.name,
            color: seeded.color,
            symbol: seeded.symbol,
            restricted: seeded.restricted,
            include_new_friends: seeded.dynamic,
            pinned: seeded.pinned,
        })
        .await?;
        for member in seeded.members {
            create!(CircleMember {
                circle_id: circle.id,
                member_id: id(*member),
            })
            .await?;
            record(circle.id, id(*member), CircleAction::Added).await?;
        }
        for former in seeded.former {
            record(circle.id, id(*former), CircleAction::Added).await?;
            record(circle.id, id(*former), CircleAction::Removed).await?;
        }
    }

    // Each owner's first circle is one they would let see whom they follow, once they choose
    // circles for it.
    for number in 1..=demos.len() {
        let owner = id(number);
        let Some(circle) = Circle::query()
            .filter(Circle::owner_id.eq(owner))
            .order_by(Circle::id)
            .first()
            .await?
        else {
            continue;
        };
        AudienceListEntry::first_or_create(
            AudienceListEntry::user_id.eq(owner) & AudienceListEntry::subject_type.eq("follow_list"),
            create!(AudienceListEntry {
                user_id: owner,
                list_id: circle.id,
                subject_type: "follow_list",
                subject_id: 0_u64,
                ability: "view",
                effect: "allow",
            }),
        )
        .await?;
    }

    // The first two have chosen circles for it, so that the screens show one in use.
    for number in [1, 2] {
        if let Some(mut rule) = AudienceRule::first_where(
            AudienceRule::user_id.eq(id(number))
                & AudienceRule::subject_type.eq("follow_list")
                & AudienceRule::ability.eq("view"),
        )
        .await?
        {
            update!(rule {
                audience: Audience::Custom.as_str(),
            })
            .await?;
        }
    }

    Ok(())
}

async fn record(circle: u64, member: u64, action: CircleAction) -> laravel::Result<()> {
    create!(CircleChange {
        circle_id: circle,
        member_id: member,
        batch: laravel::str::random(20),
        action: action,
        automatic: false,
        reverted: false,
    })
    .await?;

    Ok(())
}
