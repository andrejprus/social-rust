//! Made sets of signs in every state: two published versions with a retired sign, a set
//! closed to additions and given for a while, and a draft. The badges are drawn here from our
//! own pixels. Running it again adds nothing.

use std::io::Cursor;

use image::{ImageFormat, Rgba, RgbaImage};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};

use super::Demo;
use crate::domain::onboarding;
use crate::domain::reactions::sets::{self, Description};
use crate::domain::reactions::{self, offer};
use crate::models::{Post, PostReactionSet, Reaction, ReactionSet, ReactionSetAssignment, User};

const SIDE: u32 = 64;

/// The shape and colour of a badge; each pair is its own drawing.
#[derive(Clone, Copy)]
enum Shape {
    Disc,
    Triangle,
    Ring,
    Square,
    Diamond,
    Cross,
}

fn badge(shape: Shape, colour: [u8; 3]) -> laravel::Result<Vec<u8>> {
    let picture = RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        let middle = f64::from(SIDE - 1) / 2.0;
        let (dx, dy) = (f64::from(x) - middle, f64::from(y) - middle);
        let reach = middle - 6.0;
        let distance = (dx * dx + dy * dy).sqrt();
        let inside = match shape {
            Shape::Disc => distance <= reach,
            Shape::Triangle => dy <= reach && dy >= -reach && dx.abs() <= (dy + reach) / 2.0,
            Shape::Ring => distance <= reach && distance >= reach - 8.0,
            Shape::Square => dx.abs() <= reach - 4.0 && dy.abs() <= reach - 4.0,
            Shape::Diamond => dx.abs() + dy.abs() <= reach,
            Shape::Cross => (dx.abs() <= 7.0 && dy.abs() <= reach) || (dy.abs() <= 7.0 && dx.abs() <= reach),
        };

        Rgba([colour[0], colour[1], colour[2], if inside { 255 } else { 0 }])
    });
    let mut bytes = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .map_err(std::io::Error::other)?;

    Ok(bytes)
}

const ORANGE: [u8; 3] = [217, 72, 15];
const BLUE: [u8; 3] = [28, 126, 214];
const GREEN: [u8; 3] = [47, 158, 68];
const VIOLET: [u8; 3] = [156, 54, 181];

fn described(name: &str, section: &str, allows_multiple: bool) -> Description {
    Description {
        name: name.to_owned(),
        section: section.to_owned(),
        post_types: sets::KINDS.iter().map(|kind| (*kind).to_owned()).collect(),
        allows_multiple,
    }
}

/// Makes a draft with these signs, the last of them the neutral one. Answers with the set,
/// made now or before.
async fn draft(
    editor: u64,
    request: &str,
    description: Description,
    signs: &[(&str, Shape, [u8; 3])],
) -> laravel::Result<ReactionSet> {
    let id = sets::create(editor, &description, request)
        .await?
        .map_err(|refused| std::io::Error::other(format!("demo set refused: {refused:?}")))?;
    let mut set = ReactionSet::find_or_fail(id).await?;
    if set.published_at.is_some() {
        return Ok(set);
    }
    for (label, shape, colour) in signs {
        if sets::items(set.id).await?.iter().any(|item| item.label == *label) {
            continue;
        }
        sets::add_item(&set, label, badge(*shape, *colour)?)
            .await?
            .map_err(|refused| std::io::Error::other(format!("demo sign refused: {refused:?}")))?;
    }
    if let Some(last) = sets::items(set.id).await?.last() {
        let neutral = last.key.clone();
        update!(set {
            neutral_key: Some(neutral)
        })
        .await?;
    }

    Ok(set)
}

async fn published(set: &mut ReactionSet) -> laravel::Result<()> {
    let quick: Vec<String> = sets::items(set.id)
        .await?
        .iter()
        .take(2)
        .map(|item| item.key.clone())
        .collect();
    sets::arrange(set, &quick, &[])
        .await?
        .and(sets::publish(set).await?)
        .map_err(|refused| std::io::Error::other(format!("demo set not published: {refused:?}")))?;

    Ok(())
}

async fn lasting(editor: u64, set: &ReactionSet, kind: &str) -> laravel::Result<()> {
    let given = ReactionSetAssignment::query()
        .filter(ReactionSetAssignment::post_type.eq(kind.to_owned()))
        .filter(ReactionSetAssignment::section.eq(set.section.clone()))
        .filter(ReactionSetAssignment::ends_at.is_null())
        .exists()
        .await?;
    if !given {
        sets::assign(editor, set, kind, None)
            .await?
            .map_err(|refused| std::io::Error::other(format!("demo set not given: {refused:?}")))?;
    }

    Ok(())
}

/// A set given for a while, `starts` and `ends` days from now.
async fn for_a_while(editor: u64, set: &ReactionSet, kind: &str, starts: i64, ends: i64) -> laravel::Result<()> {
    let given = ReactionSetAssignment::query()
        .filter(ReactionSetAssignment::set_id.eq(set.id))
        .filter(ReactionSetAssignment::post_type.eq(kind.to_owned()))
        .exists()
        .await?;
    if !given {
        let now: Timestamp = laravel::now().timestamp();
        create!(ReactionSetAssignment {
            set_id: set.id,
            section: set.section.clone(),
            post_type: kind.to_owned(),
            starts_at: now + (starts * 24).hours(),
            ends_at: Some(now + (ends * 24).hours()),
            created_by: Some(editor),
        })
        .await?;
    }

    Ok(())
}

async fn pin(post: &Post, set: &ReactionSet) -> laravel::Result<()> {
    PostReactionSet::first_or_create(
        PostReactionSet::post_id.eq(post.id),
        create!(PostReactionSet {
            post_id: post.id,
            set_id: set.id,
        }),
    )
    .await?;

    Ok(())
}

pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    let mut users = Vec::new();
    for number in 1..=demos.len() {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            return Ok(());
        };
        users.push(user.id);
    }
    let editor = users[0];

    let signs = [
        ("Sunrise", Shape::Disc, ORANGE),
        ("Summit", Shape::Triangle, BLUE),
        ("Trail", Shape::Ring, GREEN),
        ("Calm", Shape::Square, VIOLET),
    ];
    let mut first = draft(editor, "demo-outdoors", described("Outdoors", "", false), &signs).await?;
    if first.published_at.is_none() {
        published(&mut first).await?;
    }
    if sets::versions(&first.key).await?.len() < 2 {
        sets::new_version(editor, &first)
            .await?
            .map_err(|refused| std::io::Error::other(format!("demo version refused: {refused:?}")))?;
    }
    let mut second = sets::versions(&first.key).await?.remove(0);
    if second.published_at.is_none() {
        if let Some(mut item) = sets::items(second.id)
            .await?
            .into_iter()
            .find(|item| item.label == "Trail")
        {
            sets::relabel(&second, &mut item, "Long walk")
                .await?
                .map_err(|refused| std::io::Error::other(format!("demo caption refused: {refused:?}")))?;
        }
        published(&mut second).await?;
    }
    if let Some(item) = sets::items(second.id)
        .await?
        .into_iter()
        .find(|item| item.label == "Summit" && item.retired_at.is_none())
    {
        sets::remove_item(&mut second, item)
            .await?
            .map_err(|refused| std::io::Error::other(format!("demo sign not retired: {refused:?}")))?;
    }
    for kind in ["text", "mixed"] {
        lasting(editor, &second, kind).await?;
    }

    let festive = [
        ("Candle", Shape::Cross, ORANGE),
        ("Frost", Shape::Diamond, BLUE),
        ("Quiet", Shape::Ring, VIOLET),
    ];
    let mut holiday = draft(editor, "demo-winter", described("Winter holidays", "", false), &festive).await?;
    if holiday.published_at.is_none() {
        published(&mut holiday).await?;
        sets::close(&holiday).await?;
    }
    for_a_while(editor, &holiday, "image", -30, -20).await?;
    for_a_while(editor, &holiday, "poll", -1, 14).await?;

    // A set of one topic that takes several signs, where that topic is offered.
    if onboarding::offered_interests().iter().any(|topic| topic == "nature") {
        let green = [
            ("Bloom", Shape::Disc, GREEN),
            ("Peak", Shape::Triangle, VIOLET),
            ("Pebble", Shape::Square, BLUE),
        ];
        let mut nature = draft(editor, "demo-nature", described("Nature notes", "nature", true), &green).await?;
        if nature.published_at.is_none() {
            published(&mut nature).await?;
        }
        lasting(editor, &nature, "image").await?;
    }

    let unfinished = described("Studio (unfinished)", "", false);
    draft(editor, "demo-draft", unfinished, &[("Sketch", Shape::Diamond, GREEN)]).await?;

    // Demo posts are stored as published without being published, so their sets are kept here:
    // some on the first version, some on the second.
    for (index, author) in users.iter().copied().enumerate().take(6) {
        let client = format!("demo-post-{}-blocks", index + 1);
        let Some(post) = Post::query()
            .filter(Post::author_id.eq(author))
            .filter(Post::client_id.eq(client.as_str()))
            .first()
            .await?
        else {
            continue;
        };
        pin(&post, if index < 3 { &first } else { &second }).await?;
        // Two readers use the signs of the post's own set.
        for reader in users.iter().copied().skip(index + 1).take(2) {
            let Some(target) = reactions::target(reader, reactions::POST, &post.public_id).await? else {
                continue;
            };
            let held = Reaction::query()
                .filter(Reaction::user_id.eq(reader))
                .filter(Reaction::target_type.eq(target.kind))
                .filter(Reaction::target_id.eq(target.id))
                .filter(Reaction::set_id.gt(0_i64))
                .exists()
                .await?;
            if held {
                continue;
            }
            if let Some(sign) = offer::of(&target.post).await?.tokens.first() {
                reactions::apply(reader, &target, sign, true, false).await?;
            }
        }
    }

    Ok(())
}
