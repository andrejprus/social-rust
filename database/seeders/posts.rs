//! Posts of the demo accounts: every audience, both stages, every block, a temporary link and
//! a traced change. Rows are written directly: seeding sends no mail and dispatches nothing.
//!
//! No image model is installed, so the pictures are plain colour studies made here.

use std::collections::BTreeMap;
use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use laravel::db::{self, col, seeder};
use laravel::model::{create, update};
use laravel::storage;
use laravel::time::{Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::domain::media;
use crate::domain::onboarding;
use crate::domain::posts::audience::{self, Choice};
use crate::domain::posts::content::{
    self, Block, Column, Item, ListStyle, Mark, MarkKind, Poll, PollChoice, PollMode, Ratio,
};
use crate::domain::posts::drafts;
use crate::domain::posts::polls::{self, Answer, Cast};
use crate::models::{
    Audience, BulkStatus, Circle, CoauthorStatus, EditKind, ExceptionRule, LinkCard, LinkStatus, MEDIA_DISK,
    MediaAsset, MediaStatus, MentionStatus, PollOption, Post, PostAttachment, PostAudienceChange, PostAudienceList,
    PostAudienceMember, PostBlockUsage, PostCoauthor, PostLinkCard, PostMention, PostPoll, PostPublishRun,
    PostQueuePause, PostRevision, PostShareLink, PostStage, PostTopic, PrivacyBulkChange, RevisionKind, RunStatus,
    User,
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

/// What one account's post of every kind of block says.
struct Showcase {
    heading: &'static str,
    /// The intro, and the word of it that is set in bold.
    intro: (&'static str, &'static str),
    quote: (&'static str, &'static str),
    list: (ListStyle, [&'static str; 3]),
    code: (&'static str, &'static str),
    card: &'static str,
    columns: [&'static str; 2],
}

const SHOWCASES: [Showcase; 10] = [
    Showcase {
        heading: "Printing the harbour series",
        intro: (
            "Three papers on trial this week, and only one kept the shadows open.",
            "one",
        ),
        quote: ("Meter for the light you want to keep.", "Note from my first darkroom"),
        list: (
            ListStyle::Check,
            ["Cut the test strips", "Soak the cotton rag", "Label the drying rack"],
        ),
        code: (
            "python",
            "stops = [1, 2, 4, 8]\nfor seconds in stops:\n    print(f\"expose {seconds}s\")",
        ),
        card: "Prints go on sale on the first of spring.",
        columns: ["Matte: soft and quiet.", "Gloss: deeper blacks, more glare."],
    },
    Showcase {
        heading: "The dough, by the numbers",
        intro: (
            "Hydration went up to seventy eight percent and the crumb finally opened.",
            "hydration",
        ),
        quote: ("Watch the dough, not the clock.", "A baker at the Saturday market"),
        list: (
            ListStyle::Ordered,
            [
                "Mix and rest for an hour",
                "Fold four times",
                "Proof cold for eighteen hours",
            ],
        ),
        code: (
            "javascript",
            "const flour = 500;\nconst water = flour * 0.78;\nconsole.log(water);",
        ),
        card: "Starter feeds at eight in the evening.",
        columns: ["Round tin: taller loaf.", "Open tray: more crust."],
    },
    Showcase {
        heading: "Measuring the old staircase",
        intro: (
            "Every step was drawn twice, and the second drawing disagreed with the first.",
            "twice",
        ),
        quote: (
            "A building tells you where people hurried.",
            "Lecture notes on circulation",
        ),
        list: (
            ListStyle::Bullet,
            [
                "Rise between 16 and 19 cm",
                "Treads worn on the inside",
                "One rail replaced",
            ],
        ),
        code: (
            "sql",
            "SELECT step, rise_cm\nFROM stair\nWHERE rise_cm > 18\nORDER BY step;",
        ),
        card: "The library opens the stair to visitors on Fridays.",
        columns: ["Stone: the lower flight.", "Oak: everything above the landing."],
    },
    Showcase {
        heading: "Ridge loop, second week of thaw",
        intro: (
            "The north side is still iced until noon, so start late and carry poles.",
            "iced",
        ),
        quote: ("Turn around while it is still a choice.", "My climbing partner"),
        list: (
            ListStyle::Check,
            ["Check the forecast", "Tell somebody the route", "Pack the second layer"],
        ),
        code: ("bash", "for gpx in ridge-*.gpx; do\n    echo \"$gpx\"\ndone"),
        card: "Water is available at the second marker again.",
        columns: ["Out: along the stream.", "Back: over the saddle."],
    },
    Showcase {
        heading: "Drawing a patient bird",
        intro: (
            "The heron only looks still; the neck moves a little with every breath.",
            "neck",
        ),
        quote: ("Draw what stays, then add what moves.", "Margin of an old field guide"),
        list: (
            ListStyle::Bullet,
            ["Graphite for the pose", "Ink for the legs", "A thin wash for the water"],
        ),
        code: ("css", ".plate {\n    color: slategray;\n    margin: 2rem auto;\n}"),
        card: "The book has room for two more wading birds.",
        columns: ["Spread one: the hunt.", "Spread two: the flight."],
    },
    Showcase {
        heading: "A siege on a chessboard",
        intro: (
            "We gave the defenders fewer pieces and more time, and the argument began.",
            "time",
        ),
        quote: ("Supplies decide what courage cannot.", "From the classroom wall"),
        list: (
            ListStyle::Ordered,
            ["Set the walls", "Count the grain", "Play one month each turn"],
        ),
        code: (
            "typescript",
            "const grain: number = 90;\nconst days = (mouths: number) => grain / mouths;",
        ),
        card: "Next lesson: the same siege with a river.",
        columns: ["Inside: ration and wait.", "Outside: dig and hope."],
    },
    Showcase {
        heading: "Seedlings after the night shift",
        intro: (
            "Water early, never at noon, and turn the trays so nothing leans.",
            "never",
        ),
        quote: ("A garden forgives one mistake a week.", "My neighbour over the fence"),
        list: (
            ListStyle::Check,
            ["Harden off the tomatoes", "Stake the tallest", "Save the egg boxes"],
        ),
        code: (
            "json",
            "{\n    \"tray\": 3,\n    \"sown\": \"early March\",\n    \"sprouted\": 41\n}",
        ),
        card: "Spare plants are on the doorstep, help yourself.",
        columns: ["South window: fast and thin.", "Cold frame: slow and sturdy."],
    },
    Showcase {
        heading: "A pattern in seven",
        intro: (
            "Count it out loud until your hands stop asking where the downbeat is.",
            "loud",
        ),
        quote: ("Slow is a speed you can trust.", "Every drum teacher I ever had"),
        list: (
            ListStyle::Ordered,
            ["Kick on one and four", "Snare on six", "Hats all the way through"],
        ),
        code: (
            "rust",
            "let pattern = [1, 0, 0, 1, 0, 1, 0];\nfor beat in pattern {\n    print!(\"{beat} \");\n}",
        ),
        card: "Rehearsal moves to Wednesday.",
        columns: ["Verse: brushes.", "Chorus: sticks."],
    },
    Showcase {
        heading: "Knots worth keeping",
        intro: (
            "The bowline holds a loop that does not slip, and unties after a hard day.",
            "bowline",
        ),
        quote: ("Practise it in the dark.", "Written inside a sail bag"),
        list: (
            ListStyle::Bullet,
            [
                "Bowline for a fixed loop",
                "Clove hitch for a post",
                "Reef knot for a sail",
            ],
        ),
        code: ("xml", "<knot name=\"bowline\">\n    <use>mooring</use>\n</knot>"),
        card: "Spare line is in the blue locker.",
        columns: ["Port: the old sheets.", "Starboard: the new halyard."],
    },
    Showcase {
        heading: "A quiet week, itemised",
        intro: (
            "Nothing urgent happened, which is exactly why it is worth writing down.",
            "exactly",
        ),
        quote: ("Keep one evening that belongs to nobody.", "A note on my fridge"),
        list: (
            ListStyle::Check,
            ["Finish the second book", "Walk the long way", "Ring my sister"],
        ),
        code: ("plaintext", "monday    read\ntuesday   walk\nwednesday nothing at all"),
        card: "The list for next week is shorter on purpose.",
        columns: ["Kept: mornings.", "Dropped: the news."],
    },
];

fn showcase(of: &Showcase) -> Vec<Block> {
    let (intro, strong) = of.intro;
    let from = intro
        .to_lowercase()
        .find(&strong.to_lowercase())
        .map_or(0, |at| intro[..at].encode_utf16().count());
    let card = |key: &str, text: &str| Block::Card {
        key: key.to_owned(),
        text: text.to_owned(),
        marks: Vec::new(),
    };
    let (style, lines) = &of.list;

    content::normalize(vec![
        Block::Heading {
            key: "title".to_owned(),
            level: 2,
            text: of.heading.to_owned(),
            marks: Vec::new(),
        },
        Block::Paragraph {
            key: "intro".to_owned(),
            text: intro.to_owned(),
            marks: vec![Mark {
                kind: MarkKind::Bold,
                from,
                to: from + strong.encode_utf16().count(),
                href: None,
                user: None,
                seen: None,
            }],
            align: None,
        },
        Block::Quote {
            key: "said".to_owned(),
            text: of.quote.0.to_owned(),
            marks: Vec::new(),
            source: Some(of.quote.1.to_owned()),
        },
        Block::List {
            key: "list".to_owned(),
            style: *style,
            start: 1,
            continues: false,
            items: lines
                .iter()
                .enumerate()
                .map(|(at, text)| Item {
                    text: (*text).to_owned(),
                    marks: Vec::new(),
                    depth: u8::from(at == 2),
                    checked: at == 0,
                })
                .collect(),
        },
        Block::Code {
            key: "code".to_owned(),
            language: of.code.0.to_owned(),
            line_numbers: true,
            text: of.code.1.to_owned(),
        },
        Block::Divider { key: "rule".to_owned() },
        card("note", of.card),
        Block::Columns {
            key: "pair".to_owned(),
            ratio: Ratio::Even,
            mobile_order: vec![0, 1],
            columns: ["left", "right"]
                .iter()
                .zip(of.columns)
                .map(|(key, text)| Column {
                    blocks: vec![card(key, text)],
                })
                .collect(),
        },
    ])
}

/// Every account has used these kinds of block.
async fn count_usage(author: u64, blocks: &[Block]) -> laravel::Result<()> {
    let mut uses = BTreeMap::new();
    for block in content::walk(blocks) {
        *uses.entry(block.kind()).or_insert(0_i64) += 1;
    }
    for (kind, uses) in uses {
        PostBlockUsage::first_or_create(
            PostBlockUsage::user_id.eq(author) & PostBlockUsage::block_type.eq(kind),
            create!(PostBlockUsage {
                user_id: author,
                block_type: kind,
                uses: uses,
            }),
        )
        .await?;
    }

    Ok(())
}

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
pub(super) fn picture(number: usize) -> laravel::Result<Vec<u8>> {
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
        marks: Vec::new(),
        align: None,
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
        PostStage::Shelved | PostStage::Scheduled | PostStage::Trashed => vec![RevisionKind::Draft],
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
        full_width: false,
        file: None,
    });
    let json = serde_json::to_string(&blocks)?;
    update!(revision { blocks: json }).await?;
    let format = content::format(&blocks);
    let mut post = post.clone();
    update!(post { format: format }).await?;

    Ok(())
}

/// Pictures stored before their digest was kept get one.
async fn digest_pictures() -> laravel::Result<()> {
    let bare = MediaAsset::query()
        .filter(col("media_assets.content_hash").is_null())
        .get()
        .await?;
    for mut asset in bare.into_iter() {
        // A picture without a file, as some demo states are, matches nothing.
        let Ok(bytes) = storage::disk(MEDIA_DISK)?.get(&asset.path).await else {
            continue;
        };
        update!(asset {
            content_hash: Some(media::content_hash(&bytes))
        })
        .await?;
    }

    Ok(())
}

pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    digest_pictures().await?;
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

        let blocks = showcase(&SHOWCASES[index % SHOWCASES.len()]);
        let members = Choice {
            audience: Audience::Members,
            comment: Audience::Friends,
            ..Choice::default()
        };
        post(
            author,
            &format!("demo-post-{number}-blocks"),
            PostStage::Published,
            &members,
            &blocks,
            &topics,
            age + 1,
        )
        .await?;
        count_usage(author, &blocks).await?;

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
        mentioning(author, &ids, index, &topics, age).await?;
        polling(author, &ids, index, &topics, age).await?;
        waiting(author, index, &topics).await?;
        signed(author, ids[SIGNERS[index % SIGNERS.len()] - 1], &shown).await?;
        carded(author, number, &topics, age).await?;
        echoed(author, number, number % ids.len() + 1, &topics, age).await?;
        ending(author, number, &shown, &topics, age).await?;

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

/// What becomes of the mention each account makes of the next one: every answer there is,
/// with one request waiting for the first account.
/// A post waiting for a day far enough ahead that the dispatcher of a development server
/// never sends it, and one queue held back.
async fn waiting(author: u64, index: usize, topics: &[String]) -> laravel::Result<()> {
    let number = index + 1;
    let choice = Choice::default();
    let text = paragraph("plan", WRITING[index % WRITING.len()][0]);
    let mut planned = post(
        author,
        &format!("demo-post-{number}-11"),
        PostStage::Scheduled,
        &choice,
        std::slice::from_ref(&text),
        topics,
        0,
    )
    .await?;
    let at = days_from_now(200 + i64::try_from(index).unwrap_or(0));
    let at = planned
        .scheduled_at
        .filter(|kept| *kept > days_from_now(100))
        .unwrap_or(at);
    update!(planned {
        scheduled_at: Some(at),
        scheduled_zone: Some("Europe/Vilnius".to_owned()),
        schedule_problem: Some("media".to_owned()),
    })
    .await?;
    PostPublishRun::first_or_create(
        PostPublishRun::post_id.eq(planned.id) & PostPublishRun::scheduled_at.eq(at),
        create!(PostPublishRun {
            post_id: planned.id,
            scheduled_at: at,
            status: RunStatus::Waiting,
            attempts: 1_i64,
            next_try_at: Some(at),
            last_error: Some("media".to_owned()),
        }),
    )
    .await?;
    if number == 10 {
        PostQueuePause::first_or_create(
            PostQueuePause::user_id.eq(author),
            create!(PostQueuePause { user_id: author }),
        )
        .await?;
    }

    Ok(())
}

/// Whom each account asks to sign its posts: a friend, and every account is asked once.
const SIGNERS: [usize; 10] = [10, 5, 1, 3, 4, 7, 6, 9, 8, 2];

/// A friend signs the first post, is asked about the unfinished one and approved an earlier
/// text of the scheduled one.
async fn signed(author: u64, friend: u64, shown: &Post) -> laravel::Result<()> {
    let number = shown.client_id.strip_suffix("-1").unwrap_or(&shown.client_id);
    let asked = [
        (format!("{number}-1"), CoauthorStatus::Approved, Some("first")),
        (format!("{number}-3"), CoauthorStatus::Invited, None),
        (format!("{number}-11"), CoauthorStatus::Approved, Some("earlier")),
    ];
    for (client_id, status, seen) in asked {
        let Some(post) = Post::first_where(Post::author_id.eq(author) & Post::client_id.eq(client_id)).await? else {
            continue;
        };
        let mark = seen.map(|seen| audience::hex(&Sha256::digest(seen.as_bytes())));
        // The demo posts are signed by the one account chosen here.
        PostCoauthor::query()
            .filter(PostCoauthor::post_id.eq(post.id))
            .filter(col("post_coauthors.user_id").ne(friend))
            .delete()
            .await?;
        PostCoauthor::first_or_create(
            PostCoauthor::post_id.eq(post.id) & PostCoauthor::user_id.eq(friend),
            create!(PostCoauthor {
                post_id: post.id,
                user_id: friend,
                status: status,
                approved_mark: mark,
            }),
        )
        .await?;
    }

    Ok(())
}

/// A post with an end months ahead, and one whose time is over, both pointing to the first.
async fn ending(author: u64, number: usize, shown: &Post, topics: &[String], age: i64) -> laravel::Result<()> {
    let choice = Choice {
        audience: Audience::Members,
        ..Choice::default()
    };
    for (slot, text, days) in [
        (12, "Sign-ups for the spring walk are open until the list is full.", 90),
        (13, "The winter swap table stays out this week only.", -2),
    ] {
        let mut ends = post(
            author,
            &format!("demo-post-{number}-{slot}"),
            PostStage::Published,
            &choice,
            &[paragraph("notice", text)],
            topics,
            age + 4,
        )
        .await?;
        let at = match ends.expires_at {
            // Kept, unless a date meant to be ahead has come close.
            Some(kept) if days < 0 || kept > days_from_now(30) => kept,
            _ => days_from_now(days),
        };
        let over = days < 0;
        update!(ends {
            expires_at: Some(at),
            expires_with: Some(format!("demo-promotion-{number}")),
            expiry_warned_at: over.then(|| days_ago(3)),
            expired_at: over.then_some(at),
            replacement_post_id: Some(shown.id),
        })
        .await?;
    }

    Ok(())
}

async fn card_picture(number: usize, kind: &str) -> laravel::Result<String> {
    let path = format!("card-demo-{number}-{kind}.png");
    let shade = match kind {
        "image" => 1,
        "cover" => 2,
        _ => 0,
    };
    storage::disk(MEDIA_DISK)?.put(&path, picture(number + shade)?).await?;

    Ok(path)
}

/// A post with a card written by hand: seeding asks no site anything.
async fn carded(author: u64, number: usize, topics: &[String], age: i64) -> laravel::Result<()> {
    let address = format!("https://example.com/newsletter/{number}");
    let choice = Choice {
        audience: Audience::Members,
        ..Choice::default()
    };
    let text = format!("Our neighbourhood letter for this month is here: {address}");
    let mut shown = post(
        author,
        &format!("demo-post-{number}-14"),
        PostStage::Published,
        &choice,
        &[paragraph("letter", &text)],
        topics,
        age + 1,
    )
    .await?;
    let url_key = audience::hex(&Sha256::digest(address.as_bytes()));
    let mut card = LinkCard::first_or_create(
        LinkCard::url_key.eq(url_key.clone()),
        create!(LinkCard {
            url_key: url_key,
            url: address.clone(),
            domain: "example.com",
            status: LinkStatus::Ready,
        }),
    )
    .await?;
    update!(card {
        final_url: Some(address.clone()),
        declared_url: Some(address.clone()),
        title: Some(format!("Neighbourhood letter, issue {number}")),
        description: Some("Dates, small news and who lends what this month.".to_owned()),
        publisher: Some("Example Street".to_owned()),
        lang: Some("en".to_owned()),
        icon_path: Some(card_picture(number, "icon").await?),
        image_path: Some(card_picture(number, "image").await?),
        status: LinkStatus::Ready,
        fetched_at: Some(days_ago(age)),
    })
    .await?;
    let variant = if number.is_multiple_of(2) { "narrow" } else { "wide" };
    let mut row = PostLinkCard::first_or_create(
        PostLinkCard::post_id.eq(shown.id),
        create!(PostLinkCard {
            post_id: shown.id,
            link_card_id: card.id,
            enabled: true,
            variant: variant,
            position: "below",
        }),
    )
    .await?;
    update!(row {
        link_card_id: card.id,
        title: Some("This month's letter".to_owned()),
        description: Some("Read it before Saturday.".to_owned()),
        enabled: true,
        variant: variant.to_owned(),
        position: "below".to_owned(),
        cover_path: Some(card_picture(number, "cover").await?),
        cover_alt: Some("A plain colour study of an evening sky".to_owned()),
    })
    .await?;
    update!(shown {
        canonical_url: Some(address)
    })
    .await?;

    Ok(())
}

/// The next account's letter passed on, so that the two stand as one stack where both reach
/// a reader.
async fn echoed(author: u64, number: usize, of: usize, topics: &[String], age: i64) -> laravel::Result<()> {
    let choice = Choice {
        audience: Audience::Members,
        ..Choice::default()
    };
    let text =
        format!("Worth reading before the weekend: https://www.example.com/newsletter/{of}?utm_source=neighbour");
    post(
        author,
        &format!("demo-post-{number}-19"),
        PostStage::Published,
        &choice,
        &[paragraph("letter", &text)],
        topics,
        age,
    )
    .await?;

    Ok(())
}

const ANSWERS: [MentionStatus; 10] = [
    MentionStatus::Accepted,
    MentionStatus::Pending,
    MentionStatus::Linked,
    MentionStatus::Declined,
    MentionStatus::Plain,
    MentionStatus::Cancelled,
    MentionStatus::Linked,
    MentionStatus::Accepted,
    MentionStatus::Linked,
    MentionStatus::Pending,
];

/// A post that names the next account, and a row for a name that was taken out of it again.
async fn mentioning(author: u64, ids: &[u64], index: usize, topics: &[String], age: i64) -> laravel::Result<()> {
    let next = ids[(index + 1) % ids.len()];
    let later = ids[(index + 2) % ids.len()];
    let (Some(named), Some(dropped)) = (User::find(next).await?, User::find(later).await?) else {
        return Ok(());
    };
    let status = ANSWERS[index % ANSWERS.len()];
    // Only a public mention asks for consent.
    let audience = match status {
        MentionStatus::Linked => Audience::Members,
        _ => Audience::Everyone,
    };
    let choice = Choice {
        audience,
        comment: Audience::Friends,
        ..Choice::default()
    };
    let lead = "Thank you, ";
    let text = format!("{lead}{}, for the good advice this week.", named.name);
    let from = lead.encode_utf16().count();
    let blocks = [Block::Paragraph {
        key: "thanks".to_owned(),
        marks: vec![Mark {
            kind: MarkKind::Mention,
            from,
            to: from + named.name.encode_utf16().count(),
            href: None,
            user: Some(next),
            seen: None,
        }],
        text,
        align: None,
    }];
    let thanks = post(
        author,
        &format!("demo-post-{}-9", index + 1),
        PostStage::Published,
        &choice,
        &blocks,
        topics,
        age + 2,
    )
    .await?;
    for (user_id, label, status, removed_at) in [
        (next, named.name, status, None),
        (later, dropped.name, MentionStatus::Linked, Some(days_ago(age + 1))),
    ] {
        PostMention::first_or_create(
            PostMention::post_id.eq(thanks.id) & PostMention::user_id.eq(user_id),
            create!(PostMention {
                post_id: thanks.id,
                user_id: user_id,
                mention_key: laravel::str::random(16),
                label: label,
                status: status,
                notified_at: Some(days_ago(age + 2)),
                removed_at: removed_at,
            }),
        )
        .await?;
    }

    Ok(())
}

/// The question, its hint and its answers, for each way of voting in turn.
const POLLS: [(PollMode, &str, &str, [&str; 3]); 5] = [
    (
        PollMode::Single,
        "Which evening suits the next meet-up?",
        "Pick the one you can really make.",
        ["Tuesday", "Thursday", "Saturday"],
    ),
    (
        PollMode::Multiple,
        "What should the reading list cover?",
        "Up to two subjects.",
        ["Local history", "Gardening", "Maps and walking"],
    ),
    (
        PollMode::Ranked,
        "Which route first?",
        "Your favourite in first place.",
        ["The ridge loop", "Along the river", "The old quarry"],
    ),
    (
        PollMode::Scale,
        "How was the workshop?",
        "1 is poor, 5 is excellent.",
        ["The pace", "The materials", "The room"],
    ),
    (
        PollMode::Single,
        "Tea or coffee for the break?",
        "The kettle needs to know.",
        ["Tea", "Coffee", "Water is fine"],
    ),
];

/// A poll by each account that the three after it vote on, one of them without choosing.
/// Some are over, one still hides its numbers.
async fn polling(author: u64, ids: &[u64], index: usize, topics: &[String], age: i64) -> laravel::Result<()> {
    let (mode, question, hint, answers) = POLLS[index % POLLS.len()];
    let key = "vote";
    let blocks = [Block::Poll {
        key: key.to_owned(),
        poll: Box::new(Poll {
            question: question.to_owned(),
            hint: Some(hint.to_owned()),
            mode,
            max_choices: matches!(mode, PollMode::Multiple).then_some(2),
            scale_min: i64::from(mode == PollMode::Scale),
            scale_max: if mode == PollMode::Scale { 5 } else { 0 },
            options: (1..)
                .zip(answers)
                .map(|(number, label)| PollChoice {
                    key: format!("a{number}"),
                    label: label.to_owned(),
                    media: None,
                    alt: String::new(),
                    file: None,
                })
                .collect(),
            closes_in_hours: Some(24 * 30),
            allow_additions: mode == PollMode::Single,
            hide_until_closed: mode == PollMode::Ranked,
            quorum: Some(3),
            state: None,
        }),
    }];
    let choice = Choice {
        audience: Audience::Members,
        comment: Audience::Friends,
        ..Choice::default()
    };
    let asked = post(
        author,
        &format!("demo-post-{}-10", index + 1),
        PostStage::Published,
        &choice,
        &blocks,
        topics,
        age + 3,
    )
    .await?;
    polls::sync(&asked, &blocks).await?;
    if index == 0 {
        illustrate(&asked, key, "a1", "A sky and water for the first evening").await?;
    }
    let Some(mut row) = PostPoll::first_where(PostPoll::post_id.eq(asked.id) & PostPoll::block_key.eq(key)).await?
    else {
        return Ok(());
    };
    // Open while the ballots are cast, whenever the seeder runs.
    let open_until = days_from_now(30);
    update!(row {
        closes_at: Some(open_until)
    })
    .await?;
    for turn in 1..=3 {
        let voter = ids[(index + turn) % ids.len()];
        let chosen = |option: usize, rank: Option<i64>, value: Option<i64>| Answer {
            option: format!("a{}", option % 3 + 1),
            rank,
            value,
        };
        let answers = match mode {
            _ if turn == 3 => Vec::new(),
            PollMode::Single => vec![chosen(turn, None, None)],
            PollMode::Multiple => vec![chosen(turn, None, None), chosen(turn + 1, None, None)],
            PollMode::Ranked => vec![
                chosen(turn, Some(1), None),
                chosen(turn + 1, Some(2), None),
                chosen(turn + 2, Some(3), None),
            ],
            PollMode::Scale => (0..3)
                .map(|option| chosen(option, None, Some(((turn + option) % 5 + 1) as i64)))
                .collect(),
        };
        let cast = Cast {
            abstain: turn == 3,
            answers,
        };
        polls::vote(&asked, key, voter, cast).await?;
    }
    if mode == PollMode::Single {
        polls::add_option(&asked, key, ids[(index + 1) % ids.len()], "Sunday morning").await?;
    }
    // Every other one is over by now.
    if index % 2 == 1 && mode != PollMode::Ranked {
        let ended = days_ago(1);
        update!(row { closes_at: Some(ended) }).await?;
    }

    Ok(())
}

/// Gives one answer a picture, once. It is added beside the answers, which stay as they are
/// voted on.
async fn illustrate(post: &Post, block: &str, answer: &str, alt: &str) -> laravel::Result<()> {
    if PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post.id))
        .exists()
        .await?
    {
        return Ok(());
    }
    let Some(asset) = media::store(post.author_id, picture(7)?).await? else {
        return Ok(());
    };
    create!(PostAttachment {
        post_id: post.id,
        media_asset_id: asset.id,
        block_key: answer,
        position: 0_i64,
        alt: alt,
        caption: Some("Made for this demo".to_owned()),
    })
    .await?;
    if let Some(mut revision) = PostRevision::first_where(PostRevision::post_id.eq(post.id)).await? {
        let mut blocks: Vec<Block> = serde_json::from_str(&revision.blocks)?;
        for stored in &mut blocks {
            if let Block::Poll { poll, .. } = stored {
                for option in poll.options.iter_mut().filter(|option| option.key == answer) {
                    option.media = Some(asset.id);
                    option.alt = alt.to_owned();
                }
            }
        }
        let json = serde_json::to_string(&blocks)?;
        update!(revision { blocks: json }).await?;
    }
    let Some(row) = PostPoll::first_where(PostPoll::post_id.eq(post.id) & PostPoll::block_key.eq(block)).await? else {
        return Ok(());
    };
    if let Some(mut option) =
        PollOption::first_where(PollOption::poll_id.eq(row.id) & PollOption::option_key.eq(answer)).await?
    {
        update!(option {
            media_asset_id: Some(asset.id),
            image_alt: Some(alt.to_owned()),
        })
        .await?;
    }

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
        // A scheduled post the dispatcher gave up on. Its time has passed, and a stuck run
        // is never taken up by itself.
        let stuck = Post::factory().scheduled().create().await?;
        let due = days_ago(1);
        let mut late = stuck.clone();
        update!(late {
            scheduled_at: Some(due),
            schedule_problem: Some("stuck".to_owned()),
        })
        .await?;
        create!(PostPublishRun {
            post_id: stuck.id,
            scheduled_at: due,
            status: RunStatus::Stuck,
            attempts: 5_i64,
            last_error: Some("stuck".to_owned()),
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
