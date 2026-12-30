use laravel::model::create;
use laravel::time::Timestamp;

use crate::domain::insights::{LINK, OPEN, VIEW, day_of, rollup};
use crate::domain::posts::audience;
use crate::models::{Follow, FollowStatus, Post, PostStage, ReadingSession, User, ViewEvent};

/// A number that looks chosen by chance and is the same on every run.
fn mixed(a: u64, b: u64, c: u64) -> u64 {
    (a.wrapping_mul(2_654_435_761) ^ b.wrapping_mul(40_503) ^ c.wrapping_mul(9_973)).wrapping_mul(2_246_822_519) >> 7
}

struct Look<'a> {
    id: String,
    post: &'a Post,
    reader: Option<u64>,
    kind: &'static str,
    source: &'static str,
    at: Timestamp,
    follower: bool,
    repeat: bool,
    after_end: bool,
}

async fn look(look: Look<'_>) -> laravel::Result<()> {
    if ViewEvent::first_where(ViewEvent::event_id.eq(&look.id))
        .await?
        .is_some()
    {
        return Ok(());
    }
    create!(ViewEvent {
        event_id: look.id,
        post_id: look.post.id,
        reader_id: look.reader,
        kind: look.kind,
        source: look.source,
        follower: look.follower,
        repeat: look.repeat,
        after_end: look.after_end,
        revision_id: look.post.current_revision_id,
        day: day_of(look.at),
        occurred_at: look.at,
    })
    .await?;

    Ok(())
}

/// A visit of the whole post by one reader or guest; some stop part of the way.
async fn visit(id: String, post: &Post, reader: Option<u64>, chance: u64, at: Timestamp) -> laravel::Result<()> {
    if ReadingSession::first_where(ReadingSession::session_id.eq(&id))
        .await?
        .is_some()
    {
        return Ok(());
    }
    let blocks = (post.plain_text.lines().filter(|line| !line.trim().is_empty()).count() as i64).max(1);
    let words = post.plain_text.split_whitespace().count() as i64;
    let finished = !chance.is_multiple_of(3);
    let deepest = if finished {
        blocks
    } else {
        1 + (chance / 3) as i64 % blocks
    };
    let jumped = finished && chance.is_multiple_of(11);
    let full_ms = words * 300 + 2_000;
    create!(ReadingSession {
        session_id: id,
        post_id: post.id,
        reader_id: reader,
        day: day_of(at),
        source: if chance.is_multiple_of(4) { "feed" } else { "direct" },
        mode: if chance.is_multiple_of(5) { "reader" } else { "page" },
        active_ms: if jumped {
            1_500
        } else {
            full_ms * (40 + (chance % 90) as i64) / 100
        },
        blocks: blocks,
        deepest: deepest,
        middle: deepest * 2 >= blocks,
        finished: finished,
        jumped: jumped,
        first_heading_ms: chance.is_multiple_of(2).then_some(2_000 + (chance % 9_000) as i64),
        returns: if chance.is_multiple_of(4) { "{\"0\":1}" } else { "{}" },
    })
    .await?;

    Ok(())
}

/// Views and visits of the demo publications: by members who may read them, by guests where
/// anybody may, over the time since each was published, today included.
pub(super) async fn demo() -> laravel::Result<()> {
    const SOURCES: [&str; 8] = [
        "feed",
        "feed",
        "wall",
        "topic",
        "direct",
        "notification",
        "external",
        "search",
    ];
    let users: Vec<User> = User::query()
        .filter(User::email.like("user%@example.com"))
        .get()
        .await?;
    let posts: Vec<Post> = Post::query()
        .filter(Post::author_id.is_in(users.iter().map(|user| user.id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .filter(|post| post.stage == PostStage::Published)
        .collect();
    let now: Timestamp = laravel::now().timestamp();
    for post in &posts {
        let Some(published) = post.published_at else {
            continue;
        };
        let since = (now.as_second() - published.as_second()).max(60) as u64;
        let at = |chance: u64| Timestamp::from_second(published.as_second() + (chance % since) as i64);
        let key = &post.public_id;
        for reader in users.iter().filter(|user| user.id != post.author_id) {
            if !audience::can_read(post, Some(reader.id)).await? {
                continue;
            }
            let chance = mixed(post.id, reader.id, 1);
            if chance.is_multiple_of(9) {
                continue;
            }
            let follower = Follow::query()
                .filter(Follow::follower_id.eq(reader.id))
                .filter(Follow::followed_id.eq(post.author_id))
                .get()
                .await?
                .iter()
                .any(|follow| follow.status == FollowStatus::Active);
            let times = 1 + chance % 3;
            let mut moments: Vec<Timestamp> = (0..times)
                .map(|turn| at(mixed(post.id, reader.id, 10 + turn)))
                .collect::<Result<_, _>>()?;
            moments.sort();
            for (turn, moment) in moments.into_iter().enumerate() {
                let chance = mixed(post.id, reader.id, 20 + turn as u64);
                look(Look {
                    id: format!("demo-{key}-{}-{turn}", reader.id),
                    post,
                    reader: Some(reader.id),
                    kind: if chance.is_multiple_of(3) { OPEN } else { VIEW },
                    source: SOURCES[(chance % SOURCES.len() as u64) as usize],
                    at: moment,
                    follower,
                    repeat: turn > 0,
                    after_end: false,
                })
                .await?;
            }
            visit(
                format!("demo-read-{key}-{}", reader.id),
                post,
                Some(reader.id),
                chance,
                at(chance)?,
            )
            .await?;
            if chance.is_multiple_of(4) {
                look(Look {
                    id: format!("demo-link-{key}-{}", reader.id),
                    post,
                    reader: Some(reader.id),
                    kind: LINK,
                    source: "direct",
                    at: at(chance)?,
                    follower,
                    repeat: false,
                    after_end: chance.is_multiple_of(8),
                })
                .await?;
            }
        }
        if audience::can_read(post, None).await? {
            for guest in 0..6 {
                let chance = mixed(post.id, 0, 30 + guest);
                look(Look {
                    id: format!("demo-{key}-guest-{guest}"),
                    post,
                    reader: None,
                    kind: if chance.is_multiple_of(2) { OPEN } else { VIEW },
                    source: if chance.is_multiple_of(3) { "embed" } else { "external" },
                    at: at(chance)?,
                    follower: false,
                    repeat: false,
                    after_end: false,
                })
                .await?;
                visit(
                    format!("demo-read-{key}-guest-{guest}"),
                    post,
                    None,
                    chance,
                    at(chance)?,
                )
                .await?;
            }
        }
    }
    rollup::pending().await?;

    Ok(())
}
