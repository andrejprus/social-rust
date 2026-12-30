//! Where one reader's feeds draw from, and what they keep out of them. Who may read what is
//! asked for every request, so a block or an ended friendship counts at once; the reader's
//! sources and choices are cached until they change.

use std::collections::HashMap;

use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use laravel::db::{self, Condition, col};
use sha2::{Digest, Sha256};

use super::merge::{self, Choices, Stack};
use super::reads::Marks;
use super::rules::{self, Rule, Verdicts};
use super::sets::Resolved;
use super::{EVERY_TAB, Tab, window};
use crate::domain::shared::{self, Source};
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
    /// What those rules keep out of each feed; nothing where none hides anything.
    pub verdicts: Option<Verdicts>,
    /// The reader's own set being read, where one is.
    pub set: Option<Resolved>,
    /// What the reader decided about stacks of repeats.
    pub choices: Choices,
    /// The moment the list being read was taken at.
    pub as_of: Timestamp,
    /// The stacks of each feed.
    stacks: [Vec<Stack>; 4],
}

/// The friends and topics the reader's feeds draw from, besides the follows.
#[derive(Serialize, Deserialize)]
struct Drawn {
    close: Vec<u64>,
    quiet_friends: Vec<u64>,
    topics: Vec<String>,
}

impl Drawn {
    async fn cached(viewer: u64) -> laravel::Result<Self> {
        let sources = [Source::Own(viewer), Source::Graph];

        shared::remember(
            viewer,
            "feed-sources",
            &sources,
            shared::NUMBERS_MINUTES,
            || async move {
                Ok(Self {
                    close: friends::close_ids(viewer).await?,
                    quiet_friends: friends::muted_ids(viewer).await?,
                    topics: subscribed_topics(viewer).await?,
                })
            },
        )
        .await
    }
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
pub(super) fn marked(topics: Vec<String>) -> Condition {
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
        Self::reading(viewer, true, None).await
    }

    /// `apply` is false where the reader asked for everything, their rules set aside.
    pub async fn with_rules(viewer: u64, apply: bool) -> laravel::Result<Self> {
        Self::reading(viewer, apply, None).await
    }

    /// The same while one of the reader's own sets is read.
    pub async fn reading(viewer: u64, apply: bool, set: Option<Resolved>) -> laravel::Result<Self> {
        let drawn = Drawn::cached(viewer).await?;
        let mut scope = Self {
            viewer,
            follows: follows::reaching(viewer).await?,
            close: drawn.close,
            quiet_friends: drawn.quiet_friends,
            topics: drawn.topics,
            mutes: running_mutes(viewer).await?,
            marks: Marks::of(viewer).await?,
            rules: match apply {
                true => rules::cached_active(viewer).await?,
                false => Vec::new(),
            },
            verdicts: None,
            set,
            choices: Choices::cached(viewer).await?,
            as_of: laravel::now().timestamp(),
            stacks: Default::default(),
        };
        scope.sift().await?;
        scope.stacks = merge::of_feeds(&scope, &scope.choices).await?;

        Ok(scope)
    }

    /// Stacks the repeats as they stood at `as_of`, where a list taken then is read.
    pub async fn read_at(&mut self, as_of: Timestamp) -> laravel::Result<()> {
        if as_of == self.as_of {
            return Ok(());
        }
        self.as_of = as_of;
        self.stacks = merge::of_feeds(self, &self.choices).await?;

        Ok(())
    }

    /// Puts another of the reader's sets in the place of the one read, for counting.
    pub async fn read_set(&mut self, set: Resolved) -> laravel::Result<()> {
        self.set = Some(set);
        self.sift().await
    }

    async fn sift(&mut self) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        // Every tab holds a part of the common one; a set may draw from elsewhere too.
        let verdicts = rules::sift(self.viewer, &self.rules, || {
            let mut sources = self.sources(Tab::All);
            if self.set.is_some() {
                sources |= self.sources(Tab::Set);
            }

            window::readable(self.viewer, now) & sources & col("posts.author_id").ne(self.viewer)
        })
        .await?;
        self.verdicts = verdicts;

        Ok(())
    }

    /// The stack whose card `post` is in `tab`. A set stacks nothing.
    pub fn stack(&self, tab: Tab, post: u64) -> Option<&Stack> {
        self.stacks.get(tab as usize)?.iter().find(|stack| stack.lead == post)
    }

    /// What does not stand on its own in `tab`: the copies the reader hid, and, unless the
    /// list is narrowed, those stacked under another post.
    pub fn unfolded(&self, tab: Tab, narrowed: bool) -> Condition {
        let mut folded: Vec<u64> = self.choices.hidden.iter().copied().collect();
        if !narrowed && let Some(stacks) = self.stacks.get(tab as usize) {
            folded.extend(stacks.iter().flat_map(|stack| stack.folded.iter().copied()));
        }

        !col("posts.id").is_in(folded)
    }

    /// A short name for everything of the reader's own that decides what a list holds: a
    /// list kept under another one may miss what is wanted now.
    pub fn stamp(&self) -> String {
        let mutes: Vec<(&str, &str, &str)> = self
            .mutes
            .iter()
            .map(|mute| (mute.kind.as_str(), mute.key.as_str(), mute.tab.as_str()))
            .collect();
        let follows: Vec<(u64, bool, i64, &str)> = self
            .follows
            .iter()
            .map(|row| {
                (
                    row.followed_id,
                    follows::is_paused(row),
                    row.fave_rank,
                    row.topics.as_str(),
                )
            })
            .collect();
        let mut close = self.close.clone();
        close.sort_unstable();
        let mut hidden: Vec<u64> = self.choices.hidden.iter().copied().collect();
        hidden.sort_unstable();
        let held = format!(
            "{:?}|{mutes:?}|{follows:?}|{close:?}|{:?}|{:?}|{hidden:?}",
            self.rules, self.quiet_friends, self.topics
        );

        Sha256::digest(held)
            .iter()
            .take(12)
            .map(|byte| format!("{byte:02x}"))
            .collect()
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
            Tab::Set => self.set.as_ref().map_or_else(|| by(Vec::new()), Resolved::sources),
        }
    }

    /// What `tab` is made of as of `slice`: its sources, and for a set its conditions too.
    pub fn drawn(&self, tab: Tab, slice: Timestamp) -> Condition {
        match (&self.set, tab) {
            (Some(set), Tab::Set) => set.condition(slice),
            _ => self.sources(tab),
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
            Tab::Set => self.set.as_ref().is_some_and(Resolved::has_sources),
        })
    }

    /// What the reader keeps out of `tab`, by mutes and by rules. Their own posts are never
    /// kept from them.
    pub fn allowed(&self, tab: Tab) -> Condition {
        let mut allowed = self.unmuted(tab);
        if let Some(verdicts) = &self.verdicts {
            allowed &= !col("posts.id").is_in(verdicts.hidden(tab));
        }

        allowed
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
