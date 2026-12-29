//! Each demo reader's feed: how it opens, the topics followed, what is kept out, favourite
//! authors and what was already read. Nothing is sent to anybody.

use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::domain::feed::EVERY_TAB;
use crate::domain::onboarding;
use crate::domain::posts::audience;
use crate::models::{FeedPreference, FeedRead, FeedSubscription, Follow, Mute, Post, User};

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
    ("all", "top", true, true, "newest", 100),
    ("all", "resume", true, false, "faves", 75),
    ("faves", "top", false, true, "faves", 50),
    ("all", "top", false, true, "newest", 100),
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

        let posts = Post::query()
            .filter(audience::readable_by(Some(user)) & col("posts.stage").eq("published"))
            .order_by(Post::published_at.desc())
            .limit(6)
            .get()
            .await?;
        // The newest two stay unread, where there are enough to choose from.
        let skip = posts.len().saturating_sub(1).min(2);
        let read: Vec<u64> = posts.iter().skip(skip).map(|post| post.id).collect();
        for post in &read {
            let known = FeedRead::query().filter(FeedRead::user_id.eq(user) & FeedRead::post_id.eq(*post));
            if known.first().await?.is_none() {
                create!(FeedRead {
                    user_id: user,
                    post_id: *post,
                    seen_at: now - 2.hours(),
                })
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
        update!(preference {
            tab: tab.to_owned(),
            open_at: open_at.to_owned(),
            remember_tab: remember_tab,
            auto_refresh: auto_refresh,
            order_by: order_by.to_owned(),
            fave_share: fave_share,
            welcome_seen: true,
            slice_at: Some(now - 2.hours()),
            last_visit_at: Some(now - 2.hours()),
            previous_visit_at: Some(now - 26.hours()),
            last_post_id: last_post,
        })
        .await?;
    }

    Ok(())
}
