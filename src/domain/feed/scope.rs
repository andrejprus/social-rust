//! Where one reader's feeds draw from, and what they keep out of them. Read anew for every
//! request: a block, an ended friendship or a mute counts at once.

use std::collections::HashMap;

use laravel::db::{self, Condition, col};

use super::merge::{self, Choices, Stack};
use super::reads::Marks;
use super::rules::{self, Rule, Skip};
use super::{EVERY_TAB, Tab, window};
use crate::domain::{blocking, follows, friends, onboarding};
use crate::models::{FeedSubscription, Follow, Mute};

#[derive(Debug)]
pub struct Scope {
    pub viewer: u64,
    /// Every active follow that reaches the reader, paused ones included.
    pub follows: Vec<Follow>,
    pub close: Vec<u64>,
    /// Friends whose posts the reader asked not to see.
    quiet_friends: Vec<u64>,
    /// The public topics the reader subscribed to.
    pub topics: Vec<String>,
    /// The mutes that run now.
    pub mutes: Vec<Mute>,
    /// What counts as read.
    pub marks: Marks,
    /// The reader's rules that hold today, in order; none where they are set aside.
    pub rules: Vec<Rule>,
    /// What those rules keep out of each feed.
    skipped: [Vec<Skip>; 4],
    /// What the reader decided about stacks of repeats.
    pub choices: Choices,
    /// The stacks of each feed.
    stacks: [Vec<Stack>; 4],
}

/// Mutes without an end, or whose end is still ahead.
pub(super) async fn running_mutes(viewer: u64) -> laravel::Result<Vec<Mute>> {
    let now = laravel::now().timestamp();

    Ok(Mute::query()
        .filter(Mute::user_id.eq(viewer))
        .filter(col("mutes.until_at").is_null() | col("mutes.until_at").gt(now))
        .order_by(Mute::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// The topics the reader follows that the portal still offers.
pub(super) async fn subscribed_topics(viewer: u64) -> laravel::Result<Vec<String>> {
    let offered = onboarding::offered_interests();

    Ok(FeedSubscription::query()
        .filter(FeedSubscription::user_id.eq(viewer) & FeedSubscription::kind.eq("topic"))
        .order_by(FeedSubscription::key)
        .get()
        .await?
        .iter()
        .map(|row| row.key.clone())
        .filter(|key| offered.contains(key))
        .collect())
}

/// Posts marked with one of `topics`.
fn marked(topics: Vec<String>) -> Condition {
    col("posts.id").is_in(
        db::table("post_topics")
            .select(["post_id"])
            .filter(col("post_topics.topic").is_in(topics)),
    )
}

/// Posts of a followed public topic: only those open to every member.
pub(super) fn of_topics(topics: Vec<String>) -> Condition {
    marked(topics) & col("posts.audience").is_in(vec!["everyone", "members"])
}

impl Scope {
    pub async fn of(viewer: u64) -> laravel::Result<Self> {
        Self::with_rules(viewer, true).await
    }

    /// `apply` is false where the reader asked for everything, their rules set aside.
    pub async fn with_rules(viewer: u64, apply: bool) -> laravel::Result<Self> {
        let mut scope = Self {
            viewer,
            follows: follows::reaching(viewer).await?,
            close: friends::close_ids(viewer).await?,
            quiet_friends: friends::muted_ids(viewer).await?,
            topics: subscribed_topics(viewer).await?,
            mutes: running_mutes(viewer).await?,
            marks: Marks::of(viewer).await?,
            rules: match apply {
                true => rules::active(viewer).await?,
                false => Vec::new(),
            },
            skipped: Default::default(),
            choices: Choices::of(viewer).await?,
            stacks: Default::default(),
        };
        let now = laravel::now().timestamp();
        // Every tab holds a part of the common one, so one look covers them all.
        scope.skipped = rules::sift(viewer, &scope.rules, || {
            window::readable(viewer, now) & scope.sources(Tab::All) & col("posts.author_id").ne(viewer)
        })
        .await?;
        scope.stacks = merge::of_feeds(&scope, &scope.choices).await?;

        Ok(scope)
    }

    /// The stack whose card `post` is in `tab`.
    pub fn stack(&self, tab: Tab, post: u64) -> Option<&Stack> {
        self.stacks[tab as usize].iter().find(|stack| stack.lead == post)
    }

    /// What does not stand on its own in `tab`: the copies the reader hid, and, unless the
    /// list is narrowed, those stacked under another post.
    pub fn unfolded(&self, tab: Tab, narrowed: bool) -> Condition {
        let mut folded: Vec<u64> = self.choices.hidden.iter().copied().collect();
        if !narrowed {
            folded.extend(
                self.stacks[tab as usize]
                    .iter()
                    .flat_map(|stack| stack.folded.iter().copied()),
            );
        }

        !col("posts.id").is_in(folded)
    }

    /// What the reader's rules keep out of `tab`, the newest first.
    pub fn skipped(&self, tab: Tab) -> &[Skip] {
        &self.skipped[tab as usize]
    }

    /// The followed authors whose follow is not paused.
    pub fn followed(&self) -> Vec<u64> {
        self.follows
            .iter()
            .filter(|row| !follows::is_paused(row))
            .map(|row| row.followed_id)
            .collect()
    }

    /// Favourite authors with their places, 1 the highest.
    pub fn faves(&self) -> HashMap<u64, i64> {
        self.follows
            .iter()
            .filter(|row| row.fave_rank > 0 && !follows::is_paused(row))
            .map(|row| (row.followed_id, row.fave_rank))
            .collect()
    }

    /// Whether a mute holds in `tab`.
    fn holds(mute: &Mute, tab: Tab) -> bool {
        mute.tab == EVERY_TAB || mute.tab == tab.as_str()
    }

    fn muted(&self, kind: &str, tab: Tab) -> impl Iterator<Item = &str> {
        self.mutes
            .iter()
            .filter(move |mute| mute.kind == kind && Self::holds(mute, tab))
            .map(|mute| mute.key.as_str())
    }

    /// The posts `tab` draws from, before anything is kept out.
    pub fn sources(&self, tab: Tab) -> Condition {
        let by = |authors: Vec<u64>| col("posts.author_id").is_in(authors);

        match tab {
            Tab::All => {
                col("posts.author_id").eq(self.viewer)
                    | friends::ids_condition("posts.author_id", self.viewer)
                    | by(self.followed())
                    | of_topics(self.topics.clone())
            }
            Tab::Following => by(self.followed()) | of_topics(self.topics.clone()),
            Tab::Close => by(self.close.clone()),
            Tab::Faves => by(self.faves().into_keys().collect()),
        }
    }

    /// Whether `tab` has any source besides the reader themselves.
    pub async fn has_sources(&self, tab: Tab) -> laravel::Result<bool> {
        let followed = !self.followed().is_empty() || !self.topics.is_empty();

        Ok(match tab {
            Tab::All => followed || friends_any(self.viewer).await?,
            Tab::Following => followed,
            Tab::Close => !self.close.is_empty(),
            Tab::Faves => !self.faves().is_empty(),
        })
    }

    /// What the reader keeps out of `tab`, by mutes and by rules. Their own posts are never
    /// kept from them.
    pub fn allowed(&self, tab: Tab) -> Condition {
        let skipped: Vec<u64> = self.skipped(tab).iter().map(|skip| skip.post).collect();

        self.unmuted(tab) & !col("posts.id").is_in(skipped)
    }

    /// The same without the rules.
    pub fn unmuted(&self, tab: Tab) -> Condition {
        let mut authors: Vec<u64> = self.quiet_friends.clone();
        authors.extend(
            self.follows
                .iter()
                .filter(|row| follows::is_paused(row))
                .map(|row| row.followed_id),
        );
        authors.extend(self.muted("author", tab).filter_map(|key| key.parse::<u64>().ok()));
        let topics: Vec<String> = self.muted("topic", tab).map(str::to_owned).collect();

        let mut wanted = !col("posts.author_id").is_in(authors)
            & !col("posts.author_id").is_in(blocking::quieted_ids(self.viewer))
            & !marked(topics);
        // Of an author followed for some topics only, the rest is not wanted.
        for row in &self.follows {
            let chosen: Vec<String> = serde_json::from_str(&row.topics).unwrap_or_default();
            if !chosen.is_empty() {
                wanted &= !(col("posts.author_id").eq(row.followed_id) & !marked(chosen));
            }
        }

        col("posts.author_id").eq(self.viewer) | wanted
    }
}

async fn friends_any(viewer: u64) -> laravel::Result<bool> {
    crate::models::User::query()
        .filter(friends::ids_condition("users.id", viewer))
        .exists()
        .await
}
