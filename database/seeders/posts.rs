//! Posts of the demo accounts: every audience, both stages, every block, a temporary link and
//! a traced change. Rows are written directly: seeding sends no mail and dispatches nothing.
//!
//! No image model is installed, so the pictures are plain colour studies made here.

use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use laravel::db::{self, seeder};
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::domain::media;
use crate::domain::onboarding;
use crate::domain::posts::audience::{self, Choice};
use crate::domain::posts::content::{self, Block};
use crate::domain::posts::drafts;
use crate::models::{
    Audience, BulkStatus, Circle, EditKind, ExceptionRule, MediaAsset, MediaStatus, Post, PostAttachment,
    PostAudienceChange, PostAudienceList, PostAudienceMember, PostRevision, PostShareLink, PostStage, PostTopic,
    PrivacyBulkChange, RevisionKind, User,
};

use super::{Demo, ensure_not_production};

/// The title line, a second paragraph and what the picture of the first post shows.
const WRITING: [[&str; 3]; 10] = [
    [
        "Caught the harbour just before sunrise this morning.",
        "The water was flat enough to double every mast. I will print two of these for the spring sale.",
        "Colour study of a pale sunrise over still water",
    ],
    [
        "Sourdough notes, week twelve: a longer cold proof finally gave an open crumb.",
        "Eighteen hours in the fridge, then straight into a very hot pot.",
        "Colour study in warm crust browns",
    ],
    [
        "Measured the spiral staircase in the old library today.",
        "Thirty four steps, and no two of them the same depth.",
        "Colour study in stone greys and afternoon light",
    ],
    [
        "Ridge trail is clear of snow up to the second marker.",
        "Bring poles for the descent, the north side is still slippery.",
        "Colour study of a green ridge under a clear sky",
    ],
    [
        "Finished the heron spread for the bird book.",
        "Grey herons are mostly patience with a beak attached.",
        "Colour study in slate blue and reed green",
    ],
    [
        "My students rebuilt a siege from the chessboard outwards.",
        "Nobody agreed on who won, which was the point of the lesson.",
        "Colour study in parchment tones",
    ],
    [
        "Tomato seedlings survived their first cold night.",
        "Night shifts mean I water them at seven in the morning, and they do not mind.",
        "Colour study of garden greens",
    ],
    [
        "New drum pattern, played slowly first and then far too fast.",
        "The neighbours have been informed.",
        "Colour study in stage red and amber",
    ],
    [
        "Tied my first decent bowline without looking.",
        "Forty years of flying, and a rope still humbles me.",
        "Colour study of a sail on deep blue",
    ],
    [
        "A quiet week: two books, one long walk, no calls.",
        "Writing this one down mostly for myself.",
        "Colour study in evening violet",
    ],
];

/// Who reads the first post of each of the ten.
const AUDIENCES: [Audience; 10] = [
    Audience::Everyone,
    Audience::Members,
    Audience::Friends,
    Audience::Close,
    Audience::Custom,
    Audience::Everyone,
    Audience::Members,
    Audience::Friends,
    Audience::Everyone,
    Audience::OnlyMe,
];

fn days_ago(days: i64) -> Timestamp {
    laravel::now().timestamp() - (days * 24).hours()
}

fn days_from_now(days: i64) -> Timestamp {
    laravel::now().timestamp() + (days * 24).hours()
}

/// A sky, a sun and a band of ground or water, in colours that differ from post to post.
fn picture(number: usize) -> laravel::Result<Vec<u8>> {
    const SKIES: [[u8; 3]; 5] = [
        [250, 190, 150],
        [170, 205, 235],
        [215, 200, 170],
        [150, 175, 215],
        [225, 160, 190],
    ];
    const GROUNDS: [[u8; 3]; 5] = [[40, 70, 110], [120, 80, 50], [60, 110, 75], [70, 75, 90], [90, 60, 100]];
    let (width, height) = (960_u32, 640_u32);
    let sky = SKIES[number % SKIES.len()];
    let ground = GROUNDS[(number / 2) % GROUNDS.len()];
    let sun = (width / 4 + (number as u32 * 53) % (width / 2), height / 3);
    let image = RgbImage::from_fn(width, height, |x, y| {
        if y > height * 2 / 3 {
            let ripple = if (y / 7) % 2 == 0 { 12 } else { 0 };
            return Rgb(ground.map(|c| c.saturating_add(ripple)));
        }
        let (dx, dy) = (x.abs_diff(sun.0), y.abs_diff(sun.1));
        if dx * dx + dy * dy < 60 * 60 {
            return Rgb([255, 236, 190]);
        }
        let fade = (y * 60 / height) as u8;
        Rgb(sky.map(|c| c.saturating_sub(60).saturating_add(fade)))
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png)?;

    Ok(bytes.into_inner())
}

fn paragraph(key: &str, text: &str) -> Block {
    Block::Paragraph {
        key: key.to_owned(),
        text: text.to_owned(),
    }
}

/// The post of this composer key, made once and brought up to date on every run.
#[allow(clippy::too_many_arguments)]
async fn post(
    author: u64,
    client_id: &str,
    stage: PostStage,
    choice: &Choice,
    blocks: &[Block],
    topics: &[String],
    age: i64,
) -> laravel::Result<Post> {
    let existing = Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(client_id)).await?;
    let mut post = match existing {
        Some(post) => post,
        None => {
            create!(Post {
                public_id: laravel::str::random(16),
                author_id: author,
                client_id: client_id,
                stage: stage,
                audience: choice.audience.as_str(),
                comment_audience: choice.comment.as_str(),
                plain_text: "",
            })
            .await?
        }
    };
    let json = serde_json::to_string(blocks)?;
    let plain = content::plain_text(blocks);
    let went_out = matches!(stage, PostStage::Published | PostStage::Archived);
    let kinds = match stage {
        PostStage::Draft => vec![RevisionKind::Checkpoint, RevisionKind::Draft],
        PostStage::Published | PostStage::Archived => vec![RevisionKind::Published],
        PostStage::Shelved | PostStage::Trashed => vec![RevisionKind::Draft],
    };
    let mut current = None;
    // What is stored may hold a picture attached by an earlier run.
    let mut format = content::format(blocks);
    for (number, kind) in (1_i64..).zip(kinds) {
        let revision = PostRevision::first_or_create(
            PostRevision::post_id.eq(post.id) & PostRevision::number.eq(number),
            create!(PostRevision {
                post_id: post.id,
                number: number,
                editor_id: author,
                kind: kind,
                blocks: &json,
                plain_text: &plain,
            }),
        )
        .await?;
        current = Some(revision.id);
        format = content::format(&serde_json::from_str::<Vec<Block>>(&revision.blocks)?);
    }
    let published = went_out.then(|| days_ago(age));
    let published_at = post.published_at.or(published);
    update!(post {
        stage: stage,
        audience: choice.audience.as_str(),
        comment_audience: choice.comment.as_str(),
        language: "en",
        plain_text: plain,
        format: format,
        current_revision_id: current,
        allow_embed: choice.allow_embed,
        allow_reposts: choice.allow_reposts,
        indexable: choice.indexable,
        in_catalog: choice.in_catalog,
        published_at: published_at,
        announce_at: published_at.map(|at| at + 30.seconds()),
        readiness: drafts::readiness(blocks, topics, choice),
    })
    .await?;
    for topic in topics {
        PostTopic::first_or_create(
            PostTopic::post_id.eq(post.id) & PostTopic::topic.eq(topic.clone()),
            create!(PostTopic {
                post_id: post.id,
                topic: topic,
            }),
        )
        .await?;
    }

    Ok(post)
}

async fn name_person(post: u64, user: u64, rule: ExceptionRule) -> laravel::Result<()> {
    PostAudienceMember::first_or_create(
        PostAudienceMember::post_id.eq(post) & PostAudienceMember::user_id.eq(user),
        create!(PostAudienceMember {
            post_id: post,
            user_id: user,
            rule: rule,
        }),
    )
    .await?;

    Ok(())
}

/// The first post of an account carries a picture; it is made once.
async fn attach_picture(post: &Post, number: usize, alt: &str) -> laravel::Result<()> {
    if PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post.id))
        .exists()
        .await?
    {
        return Ok(());
    }
    let Some(asset) = media::store(post.author_id, picture(number)?).await? else {
        return Ok(());
    };
    create!(PostAttachment {
        post_id: post.id,
        media_asset_id: asset.id,
        block_key: "picture",
        position: 2_i64,
        alt: alt,
        caption: Some("Made for this demo".to_owned()),
    })
    .await?;
    let Some(mut revision) = PostRevision::first_where(PostRevision::post_id.eq(post.id)).await? else {
        return Ok(());
    };
    let mut blocks: Vec<Block> = serde_json::from_str(&revision.blocks)?;
    blocks.push(Block::Image {
        key: "picture".to_owned(),
        media: asset.id,
        alt: alt.to_owned(),
        caption: Some("Made for this demo".to_owned()),
    });
    let json = serde_json::to_string(&blocks)?;
    update!(revision { blocks: json }).await?;
    let format = content::format(&blocks);
    let mut post = post.clone();
    update!(post { format: format }).await?;

    Ok(())
}

pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for number in 1..=demos.len() {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            return Ok(());
        };
        ids.push(user.id);
    }
    let interests = onboarding::offered_interests();

    for (index, author) in ids.iter().copied().enumerate() {
        let number = index + 1;
        let next = ids[number % ids.len()];
        let [first, second, alt] = WRITING[index % WRITING.len()];
        let audience = AUDIENCES[index % AUDIENCES.len()];
        let topics: Vec<String> = interests
            .iter()
            .cycle()
            .skip(index)
            .take(2.min(interests.len()))
            .cloned()
            .collect();
        let open = audience == Audience::Everyone;
        let choice = Choice {
            audience,
            comment: if audience == Audience::OnlyMe {
                Audience::OnlyMe
            } else {
                Audience::Friends
            },
            allow_embed: open,
            allow_reposts: open,
            indexable: open,
            in_catalog: open,
            ..Choice::default()
        };
        let age = 3 + index as i64 * 2;
        let shown = post(
            author,
            &format!("demo-post-{number}-1"),
            PostStage::Published,
            &choice,
            &[paragraph("opening", first), paragraph("more", second)],
            &topics,
            age,
        )
        .await?;
        attach_picture(&shown, number, alt).await?;

        // A chosen list: a circle of the author's and one more person.
        if audience == Audience::Custom {
            if let Some(circle) = Circle::query()
                .filter(Circle::owner_id.eq(author))
                .order_by(Circle::id)
                .first()
                .await?
            {
                PostAudienceList::first_or_create(
                    PostAudienceList::post_id.eq(shown.id) & PostAudienceList::circle_id.eq(circle.id),
                    create!(PostAudienceList {
                        post_id: shown.id,
                        circle_id: circle.id,
                        rule: ExceptionRule::Include,
                    }),
                )
                .await?;
            }
            name_person(shown.id, next, ExceptionRule::Include).await?;
        }

        // Friends, with the next account left out: every account appears in some exception.
        let reduced = Choice {
            audience: Audience::Friends,
            comment: Audience::Friends,
            exclude_people: vec![next],
            ..Choice::default()
        };
        let narrowed = post(
            author,
            &format!("demo-post-{number}-2"),
            PostStage::Published,
            &reduced,
            &[paragraph(
                "opening",
                "A small update for friends. One name is left out on purpose.",
            )],
            &topics,
            age + 40,
        )
        .await?;
        name_person(narrowed.id, next, ExceptionRule::Exclude).await?;
        let change = PostAudienceChange::query().filter(PostAudienceChange::post_id.eq(narrowed.id));
        if change.first().await?.is_none() {
            let before = Choice {
                audience: Audience::Members,
                ..reduced.clone()
            };
            create!(PostAudienceChange {
                post_id: narrowed.id,
                actor_id: author,
                previous: serde_json::to_string(&before)?,
                current: serde_json::to_string(&reduced)?,
            })
            .await?;
        }

        // An unfinished thought, with what the form held before it was last cleared.
        post(
            author,
            &format!("demo-post-{number}-3"),
            PostStage::Draft,
            &Choice::default(),
            &[paragraph(
                "opening",
                "Half a thought about next month, to be finished later.",
            )],
            &[],
            0,
        )
        .await?;

        life(author, number, &topics, age).await?;

        // A temporary link on every other open post; its token is known to nobody.
        if number % 2 == 1 {
            let token_hash = audience::hex(&Sha256::digest(format!("demo-link-{number}").as_bytes()));
            PostShareLink::first_or_create(
                PostShareLink::token_hash.eq(token_hash.clone()),
                create!(PostShareLink {
                    post_id: shown.id,
                    token_hash: &token_hash,
                    expires_at: laravel::now().timestamp() + (24 * 7).hours(),
                }),
            )
            .await?;
        }

        // One finished narrowing of older posts.
        let finished = PrivacyBulkChange::query().filter(PrivacyBulkChange::user_id.eq(author));
        if finished.first().await?.is_none() {
            create!(PrivacyBulkChange {
                user_id: author,
                audience: Audience::Friends.as_str(),
                before_at: days_ago(365),
                max_post_id: narrowed.id,
                cursor: narrowed.id,
                matched: 1_i64,
                changed: 1_i64,
                status: BulkStatus::Done,
            })
            .await?;
        }
    }

    Ok(())
}

/// The later states of writing: a named point and a branch of the draft, a draft put aside,
/// a corrected and pinned post, an archived one and a deleted one that can still be had back.
async fn life(author: u64, number: usize, topics: &[String], age: i64) -> laravel::Result<()> {
    let friends = Choice {
        audience: Audience::Friends,
        comment: Audience::Friends,
        ..Choice::default()
    };
    let key = |index: usize| format!("demo-post-{number}-{index}");

    let Some(original) = Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(key(3))).await? else {
        return Ok(());
    };
    if let Some(mut point) =
        PostRevision::first_where(PostRevision::post_id.eq(original.id) & PostRevision::number.eq(1_i64)).await?
    {
        update!(point {
            checkpoint_name: Some("Before the cut".to_owned()),
            post_version: 1_i64,
        })
        .await?;
    }

    let mut branch = post(
        author,
        &key(4),
        PostStage::Draft,
        &friends,
        &[paragraph(
            "opening",
            "Next month, in one sentence: fewer plans, more mornings outside.",
        )],
        topics,
        0,
    )
    .await?;
    update!(branch {
        forked_from_id: Some(original.id),
        branch_purpose: Some("Try a shorter, plainer opening".to_owned()),
    })
    .await?;

    post(
        author,
        &key(5),
        PostStage::Shelved,
        &friends,
        &[paragraph(
            "opening",
            "Put aside until the weather gives me something to say.",
        )],
        &[],
        0,
    )
    .await?;

    let mut corrected = post(
        author,
        &key(6),
        PostStage::Published,
        &friends,
        &[paragraph(
            "opening",
            "The meet-up is on Thursday at six, by the old bridge.",
        )],
        topics,
        age + 7,
    )
    .await?;
    let blocks = [paragraph(
        "opening",
        "The meet-up is on Friday at six, by the old bridge.",
    )];
    let note = "The day was wrong: it is Friday.";
    let revision = PostRevision::first_or_create(
        PostRevision::post_id.eq(corrected.id) & PostRevision::number.eq(2_i64),
        create!(PostRevision {
            post_id: corrected.id,
            number: 2_i64,
            editor_id: author,
            kind: RevisionKind::Edited,
            blocks: serde_json::to_string(&blocks)?,
            plain_text: content::plain_text(&blocks),
            post_version: 2_i64,
            note: Some(note.to_owned()),
            edit_kind: Some(EditKind::Major.as_str().to_owned()),
        }),
    )
    .await?;
    let edited_at = corrected.edited_at.unwrap_or_else(|| days_ago(age + 6));
    let pinned_at = corrected.pinned_at.unwrap_or_else(|| days_ago(1));
    update!(corrected {
        current_revision_id: Some(revision.id),
        version: 2_i64,
        plain_text: content::plain_text(&blocks),
        edited_at: Some(edited_at),
        edit_note: Some(note.to_owned()),
        history_public: true,
        pinned_at: Some(pinned_at),
        pinned_until: Some(days_from_now(30)),
        pin_position: Some(0_i64),
    })
    .await?;

    let mut archived = post(
        author,
        &key(7),
        PostStage::Archived,
        &friends,
        &[paragraph(
            "opening",
            "Last season's timetable, kept for my own reference.",
        )],
        &[],
        age + 90,
    )
    .await?;
    let mark = audience::fingerprint(author, &friends, &[]).await?;
    let archived_at = archived.archived_at.unwrap_or_else(|| days_ago(5));
    update!(archived {
        archived_at: Some(archived_at),
        set_aside_audience: Some(mark.clone()),
    })
    .await?;

    let mut thrown = post(
        author,
        &key(8),
        PostStage::Trashed,
        &friends,
        &[paragraph(
            "opening",
            "A note I decided against. It can still be brought back.",
        )],
        &[],
        0,
    )
    .await?;
    // Put off again on every run: the running scheduler purges what is due.
    update!(thrown {
        trashed_at: Some(days_ago(1)),
        trashed_from: Some(PostStage::Draft.as_str().to_owned()),
        purge_after: Some(days_from_now(29)),
        set_aside_audience: Some(mark),
    })
    .await?;

    Ok(())
}

/// Seed the states a post can be in beyond the demo set: a fresh publication that can still
/// be taken back, an unknown audience and an expired link.
#[seeder]
pub async fn post_states() -> laravel::Result<()> {
    ensure_not_production(&laravel::config().app.env)?;

    db::transaction(async |_| {
        Post::factory().undoable().create().await?;
        Post::factory().unknown_audience().create().await?;
        // A draft whose picture is still being processed.
        let waiting = Post::factory().draft().create().await?;
        let asset = create!(MediaAsset {
            public_id: laravel::str::random(16),
            owner_id: waiting.author_id,
            path: format!("posts/{}.png", laravel::str::random(16)),
            mime: "image/png",
            width: 960_i64,
            height: 640_i64,
            bytes: 1_i64,
            status: MediaStatus::Processing,
        })
        .await?;
        create!(PostAttachment {
            post_id: waiting.id,
            media_asset_id: asset.id,
            block_key: "picture",
            alt: "",
        })
        .await?;
        let draft = Post::factory().draft().create().await?;
        create!(PostShareLink {
            post_id: draft.id,
            token_hash: laravel::str::random(64),
            expires_at: days_ago(1),
        })
        .await?;
        Ok(())
    })
    .await
}
