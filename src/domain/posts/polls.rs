//! Polls inside posts. The question and its answers are part of the block; publishing writes
//! what taking votes needs into tables of its own. A ballot names nobody: it is found again
//! only by a signature the application makes from the poll and the voter.

use std::collections::{BTreeMap, HashMap, HashSet};

use hmac::{Hmac, KeyInit, Mac};
use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use super::audience;
use super::content::{self, Block, MAX_OPTION, MAX_OPTIONS, PictureFile, Poll, PollChoice, PollMode};
use crate::domain::shared::{self, Source};
use crate::events::PostCountersChanged;
use crate::models::{PollAnswer, PollBallot, PollOption, Post, PostPoll, PostStage};

fn now() -> Timestamp {
    laravel::now().timestamp()
}

fn name(mode: PollMode) -> &'static str {
    match mode {
        PollMode::Single => "single",
        PollMode::Multiple => "multiple",
        PollMode::Ranked => "ranked",
        PollMode::Scale => "scale",
    }
}

/// The polls of a post, by the key of their block. Polls stand only in the post itself.
fn polls(blocks: &[Block]) -> impl Iterator<Item = (&str, &Poll)> {
    blocks.iter().filter_map(|block| match block {
        Block::Poll { key, poll } => Some((key.as_str(), poll.as_ref())),
        _ => None,
    })
}

async fn rows(post: u64) -> laravel::Result<Vec<PostPoll>> {
    Ok(PostPoll::query()
        .filter(PostPoll::post_id.eq(post))
        .order_by(PostPoll::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

async fn options(poll: u64) -> laravel::Result<Vec<PollOption>> {
    Ok(PollOption::query()
        .filter(PollOption::poll_id.eq(poll))
        .order_by(PollOption::position)
        .order_by(PollOption::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

async fn voted(poll: u64) -> laravel::Result<bool> {
    PollBallot::query().filter(PollBallot::poll_id.eq(poll)).exists().await
}

/// What voters answered to; once somebody did, none of it may change.
fn settled(poll: &Poll) -> Poll {
    Poll {
        hint: None,
        allow_additions: false,
        state: None,
        options: poll
            .options
            .iter()
            .map(|option| PollChoice {
                alt: String::new(),
                file: None,
                ..option.clone()
            })
            .collect(),
        ..poll.clone()
    }
}

/// Whether a correction from `before` to `after` would change a question somebody voted on.
pub async fn locked(post: u64, before: &[Block], after: &[Block]) -> laravel::Result<bool> {
    let before: HashMap<&str, &Poll> = polls(before).collect();
    let after: HashMap<&str, &Poll> = polls(after).collect();
    for row in rows(post).await? {
        if !voted(row.id).await? {
            continue;
        }
        let key = row.block_key.as_str();
        let kept = before
            .get(key)
            .zip(after.get(key))
            .is_some_and(|(before, after)| settled(before) == settled(after));
        if !kept {
            return Ok(true);
        }
    }

    Ok(false)
}

async fn write_options(row: u64, poll: &Poll) -> laravel::Result<()> {
    let taken: HashSet<String> = poll
        .options
        .iter()
        .map(|option| content::normalized(&option.label))
        .collect();
    let mut added = Vec::new();
    for option in options(row).await? {
        if option.voter_added && !taken.contains(&option.normalized_label) {
            added.push(option);
        } else {
            option.delete().await?;
        }
    }
    let mut position = 0_i64;
    for option in &poll.options {
        create!(PollOption {
            poll_id: row,
            option_key: option.key.clone(),
            label: option.label.clone(),
            normalized_label: content::normalized(&option.label),
            position: position,
            media_asset_id: option.media,
            image_alt: Some(option.alt.clone()).filter(|alt| !alt.is_empty()),
            voter_added: false,
        })
        .await?;
        position += 1;
    }
    for mut option in added {
        update!(option { position: position }).await?;
        position += 1;
    }

    Ok(())
}

/// Makes the tables follow the polls of a post that is out, inside the caller's transaction.
/// Answers somebody voted on stay as they are.
pub(crate) async fn sync(post: &Post, blocks: &[Block]) -> laravel::Result<()> {
    let mut held: HashMap<String, PostPoll> = rows(post.id)
        .await?
        .into_iter()
        .map(|row| (row.block_key.clone(), row))
        .collect();
    let published = post.published_at.unwrap_or_else(now);
    for (key, poll) in polls(blocks) {
        // A poll added by a later correction runs from then, not from the publication: else it
        // could be over before anybody saw it.
        let began = held.get(key).map_or_else(now, |row| row.created_at).max(published);
        let closes_at = poll.closes_in_hours.map(|hours| began + i64::from(hours).hours());
        let hint = poll.hint.clone();
        let max_choices = poll.max_choices.map(i64::from);
        let scale = (poll.mode == PollMode::Scale).then_some((poll.scale_min, poll.scale_max));
        let (scale_min, scale_max) = (scale.map(|scale| scale.0), scale.map(|scale| scale.1));
        let quorum = poll.quorum.map(i64::from);
        match held.remove(key) {
            Some(mut row) => {
                if voted(row.id).await? {
                    update!(row {
                        hint: hint,
                        allow_additions: poll.allow_additions,
                    })
                    .await?;
                    continue;
                }
                update!(row {
                    mode: name(poll.mode),
                    max_choices: max_choices,
                    scale_min: scale_min,
                    scale_max: scale_max,
                    hint: hint,
                    closes_at: closes_at,
                    allow_additions: poll.allow_additions,
                    hide_until_closed: poll.hide_until_closed,
                    quorum: quorum,
                })
                .await?;
                write_options(row.id, poll).await?;
            }
            None => {
                let row = create!(PostPoll {
                    post_id: post.id,
                    block_key: key,
                    mode: name(poll.mode),
                    max_choices: max_choices,
                    scale_min: scale_min,
                    scale_max: scale_max,
                    hint: hint,
                    closes_at: closes_at,
                    allow_additions: poll.allow_additions,
                    hide_until_closed: poll.hide_until_closed,
                    quorum: quorum,
                })
                .await?;
                write_options(row.id, poll).await?;
            }
        }
    }
    for gone in held.into_values() {
        gone.delete().await?;
    }

    shared::changed(Source::Polls).await?;

    Ok(())
}

/// Takes the polls of a publication that was taken back, ballots and all.
pub(crate) async fn withdraw(post: u64) -> laravel::Result<()> {
    for row in rows(post).await? {
        row.delete().await?;
    }

    Ok(())
}

/// The key under which one person's ballot of one poll is found.
fn ballot_key(poll: u64, user: u64) -> laravel::Result<String> {
    let key = laravel::config().app.key.clone();
    let Some(key) = key.filter(|key| !key.is_empty()) else {
        laravel::abort!(500);
    };

    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key.as_bytes()) else {
        laravel::abort!(500);
    };
    mac.update(format!("poll-ballot:{poll}:{user}").as_bytes());

    Ok(audience::hex(&mac.finalize().into_bytes()))
}

async fn ballot(poll: u64, user: u64) -> laravel::Result<Option<PollBallot>> {
    let key = ballot_key(poll, user)?;

    PollBallot::first_where(PollBallot::poll_id.eq(poll) & PollBallot::ballot_key.eq(key)).await
}

async fn answers(ballot: u64) -> laravel::Result<Vec<PollAnswer>> {
    Ok(PollAnswer::query()
        .filter(PollAnswer::ballot_id.eq(ballot))
        .order_by(PollAnswer::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// One chosen answer: its place in a ranking or its step on the scale.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Answer {
    pub option: String,
    pub rank: Option<i64>,
    pub value: Option<i64>,
}

/// What a person sends: a choice, or that they take part without one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cast {
    pub abstain: bool,
    pub answers: Vec<Answer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing was chosen.
    Nothing,
    TooMany,
    /// An answer that is not on offer, or named twice.
    Unknown,
    /// Two answers in one place, or places left out.
    Ranks,
    /// A step that is not on the scale.
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voted {
    Done,
    NotFound,
    Closed,
    Invalid(Refusal),
}

/// Whether the answers fit the way this poll is voted on.
fn fitting(row: &PostPoll, keys: &HashSet<String>, cast: &Cast) -> Result<(), Refusal> {
    if cast.abstain {
        return if cast.answers.is_empty() {
            Ok(())
        } else {
            Err(Refusal::TooMany)
        };
    }
    let count = cast.answers.len();
    if count == 0 {
        return Err(Refusal::Nothing);
    }
    let mut seen = HashSet::new();
    if !cast
        .answers
        .iter()
        .all(|answer| keys.contains(&answer.option) && seen.insert(answer.option.as_str()))
    {
        return Err(Refusal::Unknown);
    }
    let most = row
        .max_choices
        .and_then(|max| usize::try_from(max).ok())
        .unwrap_or(keys.len());
    match row.mode.as_str() {
        "single" if count > 1 => Err(Refusal::TooMany),
        "multiple" if count > most => Err(Refusal::TooMany),
        "ranked" => {
            if count > most {
                return Err(Refusal::TooMany);
            }
            let mut ranks: Vec<i64> = cast.answers.iter().filter_map(|answer| answer.rank).collect();
            ranks.sort_unstable();
            let wanted = i64::try_from(count).unwrap_or_default();
            if ranks.len() == count && ranks.into_iter().eq(1..=wanted) {
                Ok(())
            } else {
                Err(Refusal::Ranks)
            }
        }
        "scale" => {
            let (low, high) = (row.scale_min.unwrap_or(0), row.scale_max.unwrap_or(0));
            if cast
                .answers
                .iter()
                .all(|answer| answer.value.is_some_and(|value| (low..=high).contains(&value)))
            {
                Ok(())
            } else {
                Err(Refusal::Scale)
            }
        }
        "single" | "multiple" => Ok(()),
        // A way of voting this version does not know takes no votes.
        _ => Err(Refusal::Unknown),
    }
}

fn closed(row: &PostPoll) -> bool {
    row.closes_at.is_some_and(|end| end <= now())
}

/// The poll of a post this person may vote on; the caller has checked that they are verified.
async fn open_to(post: &Post, key: &str, user: u64) -> laravel::Result<Option<PostPoll>> {
    if post.stage != PostStage::Published || !audience::can_read(post, Some(user)).await? {
        return Ok(None);
    }

    PostPoll::first_where(PostPoll::post_id.eq(post.id) & PostPoll::block_key.eq(key)).await
}

/// Tells open pages that the counts of a post's poll moved.
async fn counted(post: u64) -> laravel::Result<()> {
    shared::changed(Source::Polls).await?;
    PostCountersChanged { post_id: post }.dispatch().await
}

/// Casts or replaces a ballot. Sent twice, it is counted once.
pub async fn vote(post: &Post, key: &str, user: u64, cast: Cast) -> laravel::Result<Voted> {
    db::transaction(async |_| {
        let Some(row) = open_to(post, key, user).await? else {
            return Ok(Voted::NotFound);
        };
        if closed(&row) {
            return Ok(Voted::Closed);
        }
        let offered = options(row.id).await?;
        let keys: HashSet<String> = offered.iter().map(|option| option.option_key.clone()).collect();
        if let Err(refusal) = fitting(&row, &keys, &cast) {
            return Ok(Voted::Invalid(refusal));
        }
        let held = match ballot(row.id, user).await? {
            Some(mut held) => {
                for answer in answers(held.id).await? {
                    answer.delete().await?;
                }
                update!(held { abstain: cast.abstain }).await?;
                held
            }
            None => {
                create!(PollBallot {
                    poll_id: row.id,
                    ballot_key: ballot_key(row.id, user)?,
                    abstain: cast.abstain,
                })
                .await?
            }
        };
        for answer in &cast.answers {
            let Some(option) = offered.iter().find(|option| option.option_key == answer.option) else {
                continue;
            };
            create!(PollAnswer {
                ballot_id: held.id,
                option_id: option.id,
                rank: answer.rank.filter(|_| row.mode == "ranked"),
                value: answer.value.filter(|_| row.mode == "scale"),
            })
            .await?;
        }

        counted(post.id).await?;

        Ok(Voted::Done)
    })
    .await
}

/// Takes one's own ballot back while the poll still takes votes.
pub async fn retract(post: &Post, key: &str, user: u64) -> laravel::Result<Voted> {
    db::transaction(async |_| {
        let Some(row) = open_to(post, key, user).await? else {
            return Ok(Voted::NotFound);
        };
        if closed(&row) {
            return Ok(Voted::Closed);
        }
        if let Some(held) = ballot(row.id, user).await? {
            for answer in answers(held.id).await? {
                answer.delete().await?;
            }
            held.delete().await?;
        }

        counted(post.id).await?;

        Ok(Voted::Done)
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    /// Also when the wording was there already.
    Done,
    NotFound,
    Closed,
    NotAllowed,
    Full,
    Empty,
}

/// An answer put forward by somebody who may vote, where the author lets them.
pub async fn add_option(post: &Post, key: &str, user: u64, label: &str) -> laravel::Result<Added> {
    let label: String = label.trim().to_owned();
    if label.is_empty() || content::visible_length(&label) > MAX_OPTION {
        return Ok(Added::Empty);
    }
    db::transaction(async |_| {
        let Some(row) = open_to(post, key, user).await? else {
            return Ok(Added::NotFound);
        };
        if closed(&row) {
            return Ok(Added::Closed);
        }
        if !row.allow_additions {
            return Ok(Added::NotAllowed);
        }
        let offered = options(row.id).await?;
        let wording = content::normalized(&label);
        if offered.iter().any(|option| option.normalized_label == wording) {
            return Ok(Added::Done);
        }
        if offered.len() >= MAX_OPTIONS {
            return Ok(Added::Full);
        }
        let position = offered.last().map_or(0, |option| option.position + 1);
        create!(PollOption {
            poll_id: row.id,
            option_key: format!("v{}", laravel::str::random(12)),
            label: label.clone(),
            normalized_label: wording,
            position: position,
            media_asset_id: None::<u64>,
            image_alt: None::<String>,
            voter_added: true,
        })
        .await?;

        counted(post.id).await?;

        Ok(Added::Done)
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removed {
    /// Also when it was gone already.
    Done,
    NotFound,
}

/// Takes away an answer a voter put forward, at the post author's word, closed poll or not.
/// The author's own answers are changed by editing the post. A ballot left with nothing
/// chosen goes, so that its owner may vote again; a ranking closes its gap.
pub async fn remove_option(post: &Post, key: &str, author: u64, option: &str) -> laravel::Result<Removed> {
    db::transaction(async |_| {
        if post.author_id != author || post.stage == PostStage::Trashed {
            return Ok(Removed::NotFound);
        }
        let Some(row) = PostPoll::first_where(PostPoll::post_id.eq(post.id) & PostPoll::block_key.eq(key)).await?
        else {
            return Ok(Removed::NotFound);
        };
        let Some(found) = options(row.id)
            .await?
            .into_iter()
            .find(|held| held.option_key == option)
        else {
            return Ok(Removed::Done);
        };
        if !found.voter_added {
            return Ok(Removed::NotFound);
        }
        let chosen = PollAnswer::query()
            .filter(PollAnswer::option_id.eq(found.id))
            .get()
            .await?;
        for answer in chosen.into_iter() {
            let ballot = answer.ballot_id;
            answer.delete().await?;
            let mut left = answers(ballot).await?;
            if left.is_empty() {
                if let Some(held) = PollBallot::find(ballot).await?
                    && !held.abstain
                {
                    held.delete().await?;
                }
                continue;
            }
            if row.mode == "ranked" {
                left.sort_by_key(|answer| answer.rank);
                for (place, mut answer) in (1_i64..).zip(left) {
                    update!(answer { rank: Some(place) }).await?;
                }
            }
        }
        found.delete().await?;

        counted(post.id).await?;

        Ok(Removed::Done)
    })
    .await
}

/// One line of the result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub option: String,
    /// Ballots that name the answer.
    pub votes: u64,
    /// The share of those who chose anything.
    pub percent: u64,
    /// Points of a ranking: the first place is worth the most.
    pub score: u64,
    /// How often it was ranked first.
    pub firsts: u64,
    /// The mean step on the scale, in tenths.
    pub average_tenths: Option<i64>,
    pub leading: bool,
    /// Leads together with another.
    pub tied: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quorum {
    pub needed: u64,
    /// Everybody who took part, abstentions included.
    pub taken: u64,
    pub reached: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Results {
    /// Those who chose something: what the shares are of.
    pub voters: u64,
    pub abstained: u64,
    pub lines: Vec<Line>,
    pub quorum: Option<Quorum>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Mine {
    pub abstain: bool,
    pub answers: Vec<Answer>,
}

/// A poll as one reader sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub closes_at: Option<Timestamp>,
    pub closed: bool,
    pub can_vote: bool,
    pub can_add: bool,
    /// Answers voters added, named to the post's author alone, who may remove them.
    pub added: Vec<String>,
    pub mine: Option<Mine>,
    /// Interim numbers are held back until the end; then none are sent at all.
    pub hidden: bool,
    pub results: Option<Results>,
}

/// The place and the step one ballot gave an answer.
type Given = (Option<i64>, Option<i64>);

/// The results of one poll, the same for everyone, counted again after a ballot or an answer
/// changes.
async fn cached_count(row: &PostPoll, offered: &[PollOption]) -> laravel::Result<Results> {
    let what = format!("poll:{}", row.id);
    let sources = [Source::Polls];

    shared::remember(shared::EVERYONE, &what, &sources, shared::NUMBERS_MINUTES, || {
        count(row, offered)
    })
    .await
}

async fn count(row: &PostPoll, offered: &[PollOption]) -> laravel::Result<Results> {
    let ballots = PollBallot::query().filter(PollBallot::poll_id.eq(row.id)).get().await?;
    let abstained = ballots.iter().filter(|ballot| ballot.abstain).count() as u64;
    let voters = ballots.len() as u64 - abstained;
    let given = PollAnswer::query()
        .filter(
            laravel::db::col("poll_answers.option_id").is_in(
                db::table("poll_options")
                    .select(["id"])
                    .filter(laravel::db::col("poll_options.poll_id").eq(row.id)),
            ),
        )
        .get()
        .await?;
    let mut per: BTreeMap<u64, Vec<Given>> = BTreeMap::new();
    for answer in given.iter() {
        per.entry(answer.option_id)
            .or_default()
            .push((answer.rank, answer.value));
    }
    let places = offered.len() as i64;
    let mut sums: Vec<i64> = Vec::with_capacity(offered.len());
    let mut lines: Vec<Line> = offered
        .iter()
        .map(|option| {
            let found = per.get(&option.id).map(Vec::as_slice).unwrap_or_default();
            let votes = found.len() as u64;
            let score = found
                .iter()
                .filter_map(|(rank, _)| *rank)
                .map(|rank| u64::try_from(places - rank + 1).unwrap_or(0))
                .sum();
            let firsts = found.iter().filter(|(rank, _)| *rank == Some(1)).count() as u64;
            let sum: i64 = found.iter().filter_map(|(_, value)| *value).sum();
            sums.push(sum);
            let average_tenths =
                (row.mode == "scale" && votes > 0).then(|| (sum * 10 + votes as i64 / 2) / votes as i64);

            Line {
                option: option.option_key.clone(),
                votes,
                percent: (votes * 100 + voters / 2).checked_div(voters).unwrap_or(0),
                score,
                firsts,
                average_tenths,
                leading: false,
                tied: false,
            }
        })
        .collect();
    // What decides depends on the way of voting. A mean is compared as the fraction it is:
    // rounded to tenths, two different ones can look the same.
    let weight = |at: usize| -> (i128, i128) {
        let line: &Line = &lines[at];
        match row.mode.as_str() {
            "ranked" => (i128::from(line.score), 1),
            "scale" => (i128::from(sums[at]), i128::from(line.votes.max(1))),
            _ => (i128::from(line.votes), 1),
        }
    };
    let compare = |one: (i128, i128), other: (i128, i128)| (one.0 * other.1).cmp(&(other.0 * one.1));
    let chosen: Vec<usize> = (0..lines.len()).filter(|at| lines[*at].votes > 0).collect();
    let best = chosen
        .iter()
        .map(|at| weight(*at))
        .max_by(|one, other| compare(*one, *other));
    if let Some(best) = best {
        let leaders: Vec<usize> = chosen
            .into_iter()
            .filter(|at| compare(weight(*at), best).is_eq())
            .collect();
        for at in &leaders {
            lines[*at].leading = true;
            lines[*at].tied = leaders.len() > 1;
        }
    }
    let taken = ballots.len() as u64;
    let quorum = row
        .quorum
        .and_then(|needed| u64::try_from(needed).ok())
        .map(|needed| Quorum {
            needed,
            taken,
            reached: taken >= needed,
        });

    Ok(Results {
        voters,
        abstained,
        lines,
        quorum,
    })
}

/// Puts each poll of a shown post as `viewer` sees it: the answers now on offer, the own
/// ballot and, unless they are held back, the numbers. Voting is offered only where the
/// caller says the reader may act.
pub async fn present(
    post: &Post,
    viewer: Option<u64>,
    may_act: bool,
    mut blocks: Vec<Block>,
) -> laravel::Result<Vec<Block>> {
    if post.published_at.is_none() || polls(&blocks).next().is_none() {
        return Ok(blocks);
    }
    let held: HashMap<String, PostPoll> = rows(post.id)
        .await?
        .into_iter()
        .map(|row| (row.block_key.clone(), row))
        .collect();
    for block in &mut blocks {
        let Block::Poll { key, poll } = block else {
            continue;
        };
        let Some(row) = held.get(key.as_str()) else {
            continue;
        };
        let offered = options(row.id).await?;
        let pictures: HashMap<&str, (Option<u64>, &str, Option<&PictureFile>)> = poll
            .options
            .iter()
            .map(|option| {
                (
                    option.key.as_str(),
                    (option.media, option.alt.as_str(), option.file.as_ref()),
                )
            })
            .collect();
        let choices: Vec<PollChoice> = offered
            .iter()
            .map(|option| {
                let found = pictures.get(option.option_key.as_str());

                PollChoice {
                    key: option.option_key.clone(),
                    label: option.label.clone(),
                    media: found.and_then(|found| found.0),
                    alt: found.map(|found| found.1.to_owned()).unwrap_or_default(),
                    file: found.and_then(|found| found.2.cloned()),
                }
            })
            .collect();
        let closed = closed(row);
        let mine = match viewer {
            Some(user) => match ballot(row.id, user).await? {
                Some(held) => {
                    let mut chosen = Vec::new();
                    for answer in answers(held.id).await? {
                        let Some(option) = offered.iter().find(|option| option.id == answer.option_id) else {
                            continue;
                        };
                        chosen.push(Answer {
                            option: option.option_key.clone(),
                            rank: answer.rank,
                            value: answer.value,
                        });
                    }
                    Some(Mine {
                        abstain: held.abstain,
                        answers: chosen,
                    })
                }
                None => None,
            },
            None => None,
        };
        let hidden = row.hide_until_closed && !closed;
        let can_vote = may_act && !closed && viewer.is_some() && post.stage == PostStage::Published;
        let results = if hidden {
            None
        } else {
            Some(cached_count(row, &offered).await?)
        };
        let added = if viewer == Some(post.author_id) {
            offered
                .iter()
                .filter(|option| option.voter_added)
                .map(|option| option.option_key.clone())
                .collect()
        } else {
            Vec::new()
        };
        poll.state = Some(Box::new(State {
            closes_at: row.closes_at,
            closed,
            can_vote,
            can_add: can_vote && row.allow_additions && offered.len() < MAX_OPTIONS,
            added,
            mine,
            hidden,
            results,
        }));
        poll.options = choices;
    }

    Ok(blocks)
}
