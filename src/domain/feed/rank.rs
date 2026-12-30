//! The order of a stretch of the feed that is not by time alone: what the reader weighs up or
//! down, then how posts of one author or topic are spread out. It only orders: every post that
//! comes in goes out.

use serde::{Deserialize, Serialize};

/// The orders a reader can choose.
pub const ORDERS: [&str; 5] = ["newest", "faves", "weighted", "friend_replies", "discussed"];
/// How much of a page favourites may take, in percent.
pub const SHARES: [i64; 4] = [25, 50, 75, 100];
/// Off, some, strong.
pub const LEVELS: [i64; 3] = [0, 1, 2];
/// Posts that stand between two of one author.
pub const GAPS: [i64; 3] = [0, 1, 2];
/// The most posts of one topic on a page; nought has no limit.
pub const TOPIC_CAPS: [i64; 3] = [0, 3, 5];
/// A text longer than this many characters is a long one.
pub const LONG_TEXT: usize = 600;
/// A follow younger than this many days has a new author.
pub const NEW_DAYS: i64 = 14;
/// One place in this many is kept for a new author.
const NEW_SLOT: usize = 10;
const HOUR: i64 = 3600;

/// How the reader's own order weighs and spreads posts. Everything off is plain chronology.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ranking {
    /// Favourite authors stand higher.
    pub favourites: i64,
    /// Long texts stand higher.
    pub long_texts: i64,
    /// Posts that link elsewhere stand lower.
    pub external_links: i64,
    /// Old news counts for less: posts age faster, and what was already seen stands lower.
    pub old_decay: i64,
    pub author_gap: i64,
    pub topic_cap: i64,
    pub new_authors: bool,
    pub rare_sources: bool,
}

impl Ranking {
    pub fn offered(&self) -> bool {
        [self.favourites, self.long_texts, self.external_links, self.old_decay]
            .iter()
            .all(|level| LEVELS.contains(level))
            && GAPS.contains(&self.author_gap)
            && TOPIC_CAPS.contains(&self.topic_cap)
    }

    /// The hours each factor moves a post up or down.
    pub fn hours(&self) -> [(&'static str, i64); 4] {
        [
            ("favourites", self.favourites * 24),
            ("long_texts", self.long_texts * 12),
            ("external_links", self.external_links * -12),
            // Age alone would leave the order as time has it: what the reader has had before
            // them is old news whenever it came out.
            ("old_decay", self.old_decay * -24),
        ]
    }

    /// How many times faster a post ages than by the clock.
    pub fn ageing(&self) -> i64 {
        [1, 2, 4][usize::try_from(self.old_decay).unwrap_or(0).min(2)]
    }
}

/// What the order knows of one post.
#[derive(Clone, Debug, Default)]
pub struct Candidate {
    pub id: u64,
    pub author: u64,
    /// When it came out, in seconds.
    pub at: i64,
    pub long: bool,
    /// Links to another site.
    pub external: bool,
    /// The author's place among the favourites, 1 the first and 0 none.
    pub fave_rank: i64,
    pub new_author: bool,
    /// Was on the reader's screen before.
    pub seen: bool,
    /// When a friend last replied under their own name, in seconds.
    pub friend_reply: Option<i64>,
    /// Replies of the day before the list was taken.
    pub recent_replies: u64,
    pub topics: Vec<String>,
}

/// A post in its place, with why it stands there.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Placed {
    pub id: u64,
    /// The factors that applied, with their hours.
    pub factors: Vec<(String, i64)>,
    /// Its place by time alone, from 0.
    pub chrono: usize,
    /// What moved it from the place its weight gave: `spacing`, `topic`, `share`,
    /// `new_author` or `rare`.
    pub moved: Vec<String>,
}

/// What replies under a post do to its place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Replies {
    #[default]
    Off,
    /// A post stands where the latest reply of a friend would.
    Friends,
    /// Posts that are being answered now stand higher.
    Discussed,
}

impl Replies {
    pub fn of(order: &str) -> Self {
        match order {
            "friend_replies" => Self::Friends,
            "discussed" => Self::Discussed,
            _ => Self::Off,
        }
    }
}

/// Hours one reply of the last day is worth, and the most they add.
const REPLY_HOURS: i64 = 12;
const MOST_REPLY_HOURS: i64 = 240;

/// How a stretch is ordered.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Setup {
    pub ranking: Ranking,
    #[serde(default)]
    pub replies: Replies,
    /// Favourites stand first, as far as their share of a page allows.
    pub faves_first: bool,
    pub share: i64,
}

struct Weighed<'a> {
    of: &'a Candidate,
    chrono: usize,
    factors: Vec<(String, i64)>,
    rare: bool,
    moved: Vec<String>,
}

/// `candidates` come newest first. `slice` is the moment the reading began, in seconds; ages
/// are counted from it, so that the order stays as it is while one reads.
pub fn arrange(candidates: &[Candidate], setup: Setup, slice: i64, page: usize) -> Vec<Placed> {
    arrange_after(candidates, setup, slice, page, &[])
}

/// The same for a stretch that goes on below another: `before` are the authors that one ended
/// with, the last of them last, so that the space between two posts of one author holds where
/// the stretches meet.
pub fn arrange_after(candidates: &[Candidate], setup: Setup, slice: i64, page: usize, before: &[u64]) -> Vec<Placed> {
    let ranking = setup.ranking;
    let mut weighed: Vec<(i64, i64, Weighed)> = candidates
        .iter()
        .enumerate()
        .map(|(chrono, of)| {
            let applies = [of.fave_rank > 0, of.long, of.external, of.seen];
            let mut factors: Vec<(String, i64)> = ranking
                .hours()
                .into_iter()
                .zip(applies)
                .filter(|((_, hours), applies)| *applies && *hours != 0)
                .map(|((name, hours), _)| (name.to_owned(), hours))
                .collect();
            if setup.replies == Replies::Discussed && of.recent_replies > 0 {
                let replies = i64::try_from(of.recent_replies).unwrap_or(i64::MAX);
                let hours = replies.saturating_mul(REPLY_HOURS).min(MOST_REPLY_HOURS);
                factors.push(("discussion".to_owned(), hours));
            }
            let boost: i64 = factors.iter().map(|(_, hours)| hours * HOUR).sum();
            // A friend's reply brings a post back to the moment it was written.
            let answered = of
                .friend_reply
                .filter(|at| setup.replies == Replies::Friends && *at > of.at);
            if let Some(at) = answered {
                factors.push(("friend_reply".to_owned(), (at - of.at) / HOUR));
            }
            let score = boost - (slice - answered.unwrap_or(of.at)).max(0) * ranking.ageing();
            // Favourites first: by their place, ahead of everybody else.
            let tier = match setup.faves_first && of.fave_rank > 0 {
                true => of.fave_rank,
                false => i64::MAX,
            };
            let rare = candidates.iter().filter(|other| other.author == of.author).count() == 1;

            let weighed = Weighed {
                of,
                chrono,
                factors,
                rare,
                moved: Vec::new(),
            };

            (tier, score, weighed)
        })
        .collect();
    // Equal weight is settled by time and then by the post's own number.
    weighed.sort_by(|(tier, score, one), (other_tier, other_score, two)| {
        tier.cmp(other_tier)
            .then(other_score.cmp(score))
            .then(two.of.at.cmp(&one.of.at))
            .then(two.of.id.cmp(&one.of.id))
    });
    let mut waiting: Vec<Weighed> = weighed.into_iter().map(|(_, _, one)| one).collect();
    let page = page.max(1);
    let most_faves = (page * usize::try_from(setup.share.clamp(0, 100)).unwrap_or(0) / 100).max(1);
    let mut taken: Vec<&Candidate> = Vec::new();
    let mut placed = Vec::new();
    while !waiting.is_empty() {
        let at = taken.len();
        let on_page = &taken[at - at % page..];
        let gap = usize::try_from(ranking.author_gap).unwrap_or(0);
        let broken = |one: &Candidate| {
            let mut latest = taken
                .iter()
                .rev()
                .map(|one| one.author)
                .chain(before.iter().rev().copied());
            if latest.by_ref().take(gap).any(|author| author == one.author) {
                return Some("spacing");
            }
            let cap = usize::try_from(ranking.topic_cap).unwrap_or(0);
            let crowded = |topic: &String| on_page.iter().filter(|before| before.topics.contains(topic)).count() >= cap;
            if cap > 0 && one.topics.iter().any(crowded) {
                return Some("topic");
            }
            let full = setup.faves_first
                && one.fave_rank > 0
                && on_page.iter().filter(|before| before.fave_rank > 0).count() >= most_faves;

            full.then_some("share")
        };
        // A rare source is never pushed further down than time alone would put it.
        let due = || {
            ranking
                .rare_sources
                .then(|| waiting.iter().position(|one| one.rare && one.chrono <= at))
                .flatten()
                .map(|found| (found, Some("rare")))
        };
        let fresh = || {
            let kept = ranking.new_authors
                && at % NEW_SLOT == NEW_SLOT / 2
                && !taken[at - at % NEW_SLOT..].iter().any(|one| one.new_author);

            kept.then(|| waiting.iter().position(|one| one.of.new_author))
                .flatten()
                .map(|found| (found, Some("new_author")))
        };
        // Where nothing fits the limits they give way: nothing is left out.
        let next = || {
            (
                waiting.iter().position(|one| broken(one.of).is_none()).unwrap_or(0),
                None,
            )
        };
        let (found, reason) = due().or_else(fresh).unwrap_or_else(next);
        // Those whose turn it was and who had to wait are told why.
        let held: Vec<Option<&'static str>> = waiting[..found].iter().map(|one| broken(one.of)).collect();
        for (one, why) in waiting.iter_mut().zip(held) {
            if let Some(why) = why {
                note(&mut one.moved, why);
            }
        }
        let mut one = waiting.remove(found);
        if found > 0
            && let Some(reason) = reason
        {
            note(&mut one.moved, reason);
        }
        taken.push(one.of);
        placed.push(Placed {
            id: one.of.id,
            factors: one.factors,
            chrono: one.chrono,
            moved: one.moved,
        });
    }

    placed
}

fn note(moved: &mut Vec<String>, why: &str) {
    if !moved.iter().any(|held| held == why) {
        moved.push(why.to_owned());
    }
}
