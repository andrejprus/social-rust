//! Each demo reader's feed: how it opens, the topics followed, what is kept out, favourite
//! authors and what was already read. Nothing is sent to anybody.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::storage;
use laravel::time::ToSpan;

use crate::domain::feed::EVERY_TAB;
use crate::domain::feed::display::Display;
use crate::domain::feed::merge;
use crate::domain::onboarding;
use crate::domain::posts::audience;
use crate::models::{
    FeedChoice, FeedPreference, FeedRead, FeedReadRange, FeedRule, FeedSet, FeedSetCriterion, FeedSetSource,
    FeedSubscription, Follow, MEDIA_DISK, Mute, Post, User,
};

use super::Demo;

/// Who holds whom as a favourite, in order, and how the follow was made.
const FAVOURITES: [(usize, usize, i64, &str); 7] = [
    (1, 2, 1, "manual"),
    (1, 9, 2, "address"),
    (2, 1, 1, "manual"),
    (3, 1, 1, "starter_set"),
    (5, 9, 1, "suggestion"),
    (8, 9, 1, "manual"),
    (10, 2, 1, "address"),
];

/// Tab, where to open, remembering, refreshing, order and the share of favourites.
const HABITS: [(&str, &str, bool, bool, &str, i64); 10] = [
    ("all", "top", true, true, "faves", 50),
    ("following", "resume", true, false, "newest", 100),
    ("all", "resume", false, true, "newest", 75),
    ("close", "top", true, true, "newest", 100),
    ("all", "top", false, false, "faves", 25),
    ("following", "top", true, true, "newest", 100),
    ("all", "top", true, true, "weighted", 100),
    ("all", "resume", true, false, "faves", 75),
    ("faves", "top", false, true, "faves", 50),
    ("all", "top", false, true, "newest", 100),
];

/// Priorities of one's own order: saved, the ones before and a second set.
const PRIORITIES: [&str; 3] = [
    r#"{"favourites":2,"longTexts":1,"externalLinks":1,"oldDecay":0,"authorGap":1,"topicCap":5,"newAuthors":true,"rareSources":true}"#,
    r#"{"favourites":1,"longTexts":0,"externalLinks":0,"oldDecay":0,"authorGap":0,"topicCap":0,"newAuthors":false,"rareSources":false}"#,
    r#"{"favourites":0,"longTexts":2,"externalLinks":2,"oldDecay":2,"authorGap":2,"topicCap":3,"newAuthors":false,"rareSources":true}"#,
];

/// Days the history is kept, the posts before the feed asks to go on, and the keys.
const READING: [(i64, i64, bool); 5] = [
    (90, 100, true),
    (30, 50, true),
    (365, 200, false),
    (7, 100, true),
    (0, 0, true),
];

/// Layout, teaser length, dates, where the actions stand and the skip gesture.
const LOOKS: [(&str, i64, &str, &str, &str); 5] = [
    ("cards", 600, "relative", "top", "off"),
    ("columns", 280, "relative", "top", "left"),
    ("list", 0, "full", "top", "off"),
    ("cards", 1200, "full", "bottom", "right"),
    ("grid", 600, "relative", "bottom", "off"),
];

/// Kind, words or value, what happens and where it is looked for. None of them empties a demo
/// feed.
const RULES: [(&str, &str, &str, &str); 3] = [
    ("word", "lottery\ncrypto giveaway", "hide", "body"),
    ("domain", "ads.example.net", "hide", "body"),
    ("word", "community", "keep", "title"),
];

/// Running it again brings the same rows up to date.
pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for number in 1..=demos.len() {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            return Ok(());
        };
        ids.push(user.id);
    }
    let topics = onboarding::offered_interests();
    if topics.is_empty() {
        return Ok(());
    }
    let now = laravel::now().timestamp();

    for (follower, followed, rank, via) in FAVOURITES {
        let pair = Follow::follower_id.eq(ids[follower - 1]) & Follow::followed_id.eq(ids[followed - 1]);
        if let Some(mut follow) = Follow::first_where(pair).await? {
            update!(follow {
                fave_rank: rank,
                via: via.to_owned(),
            })
            .await?;
        }
    }

    for (number, user) in ids.iter().copied().enumerate() {
        let topic = |step: usize| topics[(number + step) % topics.len()].clone();
        for (key, via) in [(topic(0), "manual"), (topic(3), "address")] {
            FeedSubscription::first_or_create(
                FeedSubscription::user_id.eq(user)
                    & FeedSubscription::kind.eq("topic")
                    & col("feed_subscriptions.key").eq(key.clone()),
                create!(FeedSubscription {
                    user_id: user,
                    kind: "topic".to_owned(),
                    key: key.clone(),
                    via: via.to_owned(),
                }),
            )
            .await?;
        }

        // A topic that is not followed, so that no demo feed is emptied by it.
        let key = topic(5);
        let tab = if number % 3 == 0 { "following" } else { EVERY_TAB };
        let reason = "Too much of it lately".to_owned();
        let mut mute = Mute::first_or_create(
            Mute::user_id.eq(user)
                & Mute::kind.eq("topic")
                & col("mutes.key").eq(key.clone())
                & col("mutes.tab").eq(tab.to_owned()),
            create!(Mute {
                user_id: user,
                kind: "topic".to_owned(),
                key: key.clone(),
                tab: tab.to_owned(),
                reason: reason.clone(),
            }),
        )
        .await?;
        update!(mute {
            until_at: Some(now + (20 * 24).hours()),
            reason: reason.clone(),
        })
        .await?;

        // Somebody the reader follows is left alone by the rules, or else the next one along.
        let except = Follow::first_where(Follow::follower_id.eq(user))
            .await?
            .map_or(ids[(number + 1) % ids.len()], |follow| follow.followed_id);
        let until = (now + (60 * 24).hours()).in_tz("UTC")?.date();
        for (place, (kind, value, action, field)) in RULES.into_iter().enumerate() {
            let mut rule = FeedRule::first_or_create(
                FeedRule::user_id.eq(user)
                    & col("feed_rules.kind").eq(kind)
                    & col("feed_rules.value").eq(value)
                    & col("feed_rules.action").eq(action),
                create!(FeedRule {
                    user_id: user,
                    kind: kind.to_owned(),
                    value: value.to_owned(),
                    action: action.to_owned(),
                    field: field.to_owned(),
                    case_sensitive: false,
                    whole_word: true,
                    include_quotes: false,
                    position: place as i64 + 1,
                    paused_tabs: "[]".to_owned(),
                    enabled: true,
                }),
            )
            .await?;
            let paused = if place == 1 { r#"["close"]"# } else { "[]" };
            update!(rule {
                except_author_id: Some(except),
                active_until: Some(until),
                paused_tabs: paused.to_owned(),
            })
            .await?;
        }

        let posts = Post::query()
            .filter(audience::readable_by(Some(user)) & col("posts.stage").eq("published"))
            .order_by(Post::published_at.desc())
            .limit(8)
            .get()
            .await?;
        // The newest two stay new, where there are enough to choose from.
        let skip = posts.len().saturating_sub(1).min(2);
        let read: Vec<u64> = posts.iter().skip(skip).map(|post| post.id).collect();
        for (place, post) in read.iter().copied().enumerate() {
            let shown = now - (2 + place as i64).hours();
            let pair = FeedRead::user_id.eq(user) & FeedRead::post_id.eq(post);
            let mut mark = FeedRead::first_or_create(
                pair,
                create!(FeedRead {
                    user_id: user,
                    post_id: post,
                    seen_at: shown,
                }),
            )
            .await?;
            // The first was only scrolled past, the second put back among the unread.
            update!(mark {
                shown_at: Some(shown),
                read_at: (place > 1).then_some(shown),
                forced_unread: place == 1,
                in_history: true,
            })
            .await?;
        }

        let times: Vec<_> = posts
            .iter()
            .skip(skip + 2)
            .filter_map(|post| post.published_at)
            .collect();
        let (from, to) = match (times.iter().min(), times.iter().max()) {
            (Some(from), Some(to)) => (*from, *to),
            _ => (now - 72.hours(), now - 48.hours()),
        };
        let mut range = FeedReadRange::first_or_create(
            FeedReadRange::user_id.eq(user) & col("feed_read_ranges.tab").eq("all"),
            create!(FeedReadRange {
                user_id: user,
                tab: "all".to_owned(),
                from_at: from,
                to_at: to,
            }),
        )
        .await?;
        update!(range {
            from_at: from,
            to_at: to,
        })
        .await?;

        // A stack left open and a preferred copy of the letter passed on.
        let letter = Post::first_where(
            Post::author_id.eq(ids[(number + 1) % ids.len()])
                & Post::client_id.eq(format!("demo-post-{}-14", (number + 1) % ids.len() + 1)),
        )
        .await?;
        if let Some(letter) = letter
            && let Some(key) = merge::keys(std::slice::from_ref(&letter)).await?.remove(&letter.id)
        {
            for kind in [merge::EXPANDED, merge::PREFER] {
                FeedChoice::first_or_create(
                    FeedChoice::user_id.eq(user)
                        & col("feed_choices.kind").eq(kind)
                        & col("feed_choices.cluster_key").eq(key.clone()),
                    create!(FeedChoice {
                        user_id: user,
                        kind: kind.to_owned(),
                        cluster_key: key.clone(),
                        post_id: letter.id,
                    }),
                )
                .await?;
            }
        }

        let (tab, open_at, remember_tab, auto_refresh, order_by, fave_share) = HABITS[number % HABITS.len()];
        let mut preference = FeedPreference::first_or_create(
            db::col("feed_preferences.user_id").eq(user),
            create!(FeedPreference {
                user_id: user,
                tab: tab.to_owned(),
                open_at: open_at.to_owned(),
                remember_tab: remember_tab,
                auto_refresh: auto_refresh,
                order_by: order_by.to_owned(),
                fave_share: fave_share,
                welcome_seen: true,
            }),
        )
        .await?;
        let last_post = read.first().copied().or(preference.last_post_id);
        // Each feed keeps its own place.
        let places = serde_json::to_string(
            &["all", "following", "close", "faves"]
                .iter()
                .enumerate()
                .filter_map(|(at, feed)| {
                    let post = read.get(at % read.len().max(1)).copied().or(last_post)?;
                    Some((*feed, post))
                })
                .collect::<std::collections::BTreeMap<_, _>>(),
        )?;
        let (layout, teaser, dates, actions, swipe) = LOOKS[number % LOOKS.len()];
        let view = serde_json::to_string(&Display {
            layout: layout.to_owned(),
            teaser,
            dates: dates.to_owned(),
            actions: actions.to_owned(),
            swipe: swipe.to_owned(),
            language: number % 2 == 0,
            source_path: number % 3 == 0,
            ..Display::default()
        })?;
        let (history_days, session_limit, keys) = READING[number % READING.len()];
        update!(preference {
            tab: tab.to_owned(),
            open_at: open_at.to_owned(),
            remember_tab: remember_tab,
            auto_refresh: auto_refresh,
            order_by: order_by.to_owned(),
            fave_share: fave_share,
            ranking: PRIORITIES[0].to_owned(),
            ranking_previous: Some(PRIORITIES[1].to_owned()),
            ranking_alt: Some(PRIORITIES[2].to_owned()),
            welcome_seen: true,
            slice_at: Some(now - 2.hours()),
            last_visit_at: Some(now - 2.hours()),
            previous_visit_at: Some(now - 26.hours()),
            last_post_id: last_post,
            last_posts: places,
            history_private: false,
            history_days: history_days,
            read_before: Some(now - (30 * 24).hours()),
            session_limit: session_limit,
            keys: keys,
            zone: "Europe/Vilnius".to_owned(),
            view: view,
        })
        .await?;
    }

    sets(&ids, &topics).await?;
    pictures(&ids).await
}

/// Every demo set without a picture of its own gets one; a set that has one keeps it.
async fn pictures(ids: &[u64]) -> laravel::Result<()> {
    let sets = FeedSet::query()
        .filter(FeedSet::user_id.is_in(ids.to_vec()))
        .filter(col("feed_sets.cover_path").is_null())
        .get()
        .await?;
    for mut set in sets.into_iter() {
        let number = usize::try_from(set.id).unwrap_or_default();
        let path = format!("set-demo-{}.png", set.id);
        storage::disk(MEDIA_DISK)?
            .put(&path, super::posts::picture(number)?)
            .await?;
        let alt = format!("Cover picture of {}: a landscape under a wide sky.", set.name);
        update!(set {
            cover_path: Some(path),
            cover_alt: Some(alt),
        })
        .await?;
    }

    Ok(())
}

/// Name, description and cover of each reader's own set.
const SETS: [(&str, &str, &str); 10] = [
    ("Morning light", "Photographs and the places they were taken.", "art"),
    (
        "Kitchen and code",
        "Bread, side projects and what goes wrong with both.",
        "food",
    ),
    ("Buildings worth a walk", "Architecture seen on foot.", "travel"),
    (
        "Trail notes",
        "Routes, weather and gear from people who go out.",
        "sport",
    ),
    ("Sound and vision", "Music and film from those I trust.", "music"),
    ("Green corner", "Gardens, parks and slow weekends.", "nature"),
    ("Workbench", "Tools, fixes and things people built.", "technology"),
    ("Book shelf", "What friends are reading this month.", "general"),
    (
        "Weekend away",
        "Short trips that fit between two working days.",
        "travel",
    ),
    ("Good news only", "The cheerful side of the people I follow.", "general"),
];

async fn set_of(user: u64, name: &str, description: &str, cover: &str) -> laravel::Result<FeedSet> {
    FeedSet::first_or_create(
        FeedSet::user_id.eq(user) & col("feed_sets.name").eq(name.to_owned()),
        create!(FeedSet {
            user_id: user,
            name: name.to_owned(),
            description: description.to_owned(),
            cover: cover.to_owned(),
            match_all: false,
            window_days: 90_i64,
            follow_updates: false,
            inherit_criteria: true,
            origin_revision: 0_i64,
            position: 1_i64,
        }),
    )
    .await
}

/// How a demo set is reached; its link is kept once made.
async fn reached(set: &mut FeedSet, place: i64, on_home: bool) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    // A season that has begun: the set shows.
    let season = (now - (10 * 24).hours()).in_tz("UTC")?.date();
    let token = set.share_token.clone().unwrap_or_else(|| laravel::str::random(32));
    update!(set {
        share_token: Some(token),
        hotkey: Some(place),
        position: place,
        on_home: on_home,
        hidden_until: Some(season),
        last_opened_at: Some(now - 20.hours()),
    })
    .await?;

    Ok(())
}

async fn source_of(set: u64, kind: &str, key: &str, private: bool, inherited: bool) -> laravel::Result<()> {
    FeedSetSource::first_or_create(
        FeedSetSource::feed_set_id.eq(set)
            & col("feed_set_sources.kind").eq(kind.to_owned())
            & col("feed_set_sources.key").eq(key.to_owned()),
        create!(FeedSetSource {
            feed_set_id: set,
            kind: kind.to_owned(),
            key: key.to_owned(),
            private: private,
            inherited: inherited,
        }),
    )
    .await?;

    Ok(())
}

async fn condition_of(set: u64, group_no: i64, field: &str, value: &str) -> laravel::Result<()> {
    FeedSetCriterion::first_or_create(
        FeedSetCriterion::feed_set_id.eq(set)
            & col("feed_set_criteria.field").eq(field.to_owned())
            & col("feed_set_criteria.value").eq(value.to_owned()),
        create!(FeedSetCriterion {
            feed_set_id: set,
            group_no: group_no,
            field: field.to_owned(),
            value: value.to_owned(),
        }),
    )
    .await?;

    Ok(())
}

/// One set of each reader's own, and a copy of the next reader's.
async fn sets(ids: &[u64], topics: &[String]) -> laravel::Result<()> {
    let mut own = Vec::new();
    for (number, user) in ids.iter().copied().enumerate() {
        let (name, description, cover) = SETS[number % SETS.len()];
        let mut set = set_of(user, name, description, cover).await?;
        reached(&mut set, 1, true).await?;
        let followed = Follow::query()
            .filter(Follow::follower_id.eq(user))
            .order_by(Follow::id)
            .limit(2)
            .get()
            .await?;
        for (place, follow) in followed.iter().enumerate() {
            source_of(set.id, "author", &follow.followed_id.to_string(), place == 1, false).await?;
        }
        source_of(set.id, "topic", &topics[number % topics.len()], false, false).await?;
        source_of(set.id, "topic", &topics[(number + 3) % topics.len()], false, false).await?;
        condition_of(set.id, 1, "language", "en").await?;
        condition_of(set.id, 2, "link", "yes").await?;
        own.push(set);
    }

    for (number, user) in ids.iter().copied().enumerate() {
        let origin = &own[(number + 1) % own.len()];
        let name = format!("{} (copy)", origin.name);
        let mut copy = set_of(user, &name, &origin.description, &origin.cover).await?;
        reached(&mut copy, 2, false).await?;
        update!(copy {
            forked_from_id: Some(origin.id),
            follow_updates: true,
            origin_revision: origin.revision,
        })
        .await?;
        for key in [
            &topics[(number + 1) % topics.len()],
            &topics[(number + 4) % topics.len()],
        ] {
            source_of(copy.id, "topic", key, false, true).await?;
        }
        // The reader's own set inside the copy.
        source_of(copy.id, "set", &own[number].id.to_string(), true, false).await?;
    }

    Ok(())
}
