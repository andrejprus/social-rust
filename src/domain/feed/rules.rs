//! The reader's own rules for what stays out of their feeds. They are tried in the reader's
//! order and the first that fits a post decides it: hide, or keep it past the rules below. One
//! matcher serves the feed, the trial run and the marked fragment, so they cannot disagree.

use std::collections::HashMap;

use laravel::db::{self, Condition, col};
use laravel::model::{create, row, update};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Tab, prefs, window};
use crate::domain::blocking;
use crate::domain::friends::{self, PersonSummary};
use crate::domain::posts::content::{self, Block, MarkKind};
use crate::domain::posts::{list, mentions, revisions};
use crate::domain::shared::{self, Source};
use crate::models::{FeedRule, FeedVerdict, Post, PostAttachment, PostRevision, User};

/// What a rule can look at. Video, galleries of video, players, rubrics and reposts are not
/// built, so no rule names them.
pub const KINDS: [&str; 4] = ["word", "gallery", "attachments", "domain"];
pub const ACTIONS: [&str; 2] = ["hide", "keep"];
pub const FIELDS: [&str; 2] = ["body", "title"];
/// "More pictures than this" that a gallery rule offers.
pub const GALLERY_OVER: [i64; 3] = [1, 3, 6];
pub const MAX_RULES: u64 = 50;
pub const MAX_TERMS: usize = 50;
pub const MAX_TERM: usize = 100;
/// The posts a trial run looks through.
const TRIED: u64 = 200;
const SAMPLES: usize = 10;
/// The posts read at once when the rules are applied.
const BATCH: u64 = 500;
/// The text kept on each side of a matched fragment.
const AROUND: usize = 40;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// The day it is for this reader.
pub async fn today(reader: u64) -> laravel::Result<Date> {
    let zone = prefs::find(reader).await?.map_or_else(String::new, |row| row.zone);
    let moment = now();

    Ok(moment.in_tz(&zone).or_else(|_| moment.in_tz("UTC"))?.date())
}

/// A rule as the matcher reads it, stored or still being tried out.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub id: u64,
    pub kind: String,
    /// The words, or the one host.
    pub terms: Vec<String>,
    /// More pictures than this, for a gallery rule.
    pub limit: i64,
    pub keep: bool,
    pub title: bool,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub include_quotes: bool,
    pub except: Option<u64>,
    pub until: Option<Date>,
    pub paused: Vec<String>,
}

fn paused_in(stored: &str) -> Vec<String> {
    serde_json::from_str(stored).unwrap_or_default()
}

impl From<&FeedRule> for Rule {
    fn from(row: &FeedRule) -> Self {
        Self {
            id: row.id,
            kind: row.kind.clone(),
            terms: row.value.lines().map(str::to_owned).collect(),
            limit: row.value.parse().unwrap_or(i64::MAX),
            keep: row.action == "keep",
            title: row.field == "title",
            case_sensitive: row.case_sensitive,
            whole_word: row.whole_word,
            include_quotes: row.include_quotes,
            except: row.except_author_id,
            until: row.active_until,
            paused: paused_in(&row.paused_tabs),
        }
    }
}

/// What the rules look at in one post.
#[derive(Debug, Default)]
pub struct Subject {
    pub post: u64,
    pub author: u64,
    /// The first heading.
    pub title: String,
    /// Every text but the quoted ones.
    pub texts: Vec<String>,
    pub quotes: Vec<String>,
    pub pictures: i64,
    pub hosts: Vec<String>,
}

/// Where a rule fitted: the text before, the part that matched and the text after.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Fragment {
    pub before: String,
    pub found: String,
    pub after: String,
}

/// The host of an address, lower case and without port; nothing for what names none.
pub fn host(address: &str) -> Option<String> {
    let address = address.trim();
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host
        .split(':')
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_lowercase();
    let named = host.contains('.')
        && !host.starts_with('.')
        && host.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-');

    named.then_some(host)
}

/// Whether `host` is `domain` or lies under it.
pub fn under(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|front| front.ends_with('.'))
}

/// One character for one, so that a place found in the folded text is the same place in the
/// written one.
fn folded(character: char, case_sensitive: bool) -> char {
    if character.is_whitespace() {
        return ' ';
    }
    if case_sensitive {
        return character;
    }

    character.to_lowercase().next().unwrap_or(character)
}

/// The place of `term` in `text`, in characters.
fn place(text: &[char], term: &str, case_sensitive: bool, whole_word: bool) -> Option<(usize, usize)> {
    let wanted: Vec<char> = term.chars().map(|c| folded(c, case_sensitive)).collect();
    if wanted.is_empty() || wanted.len() > text.len() {
        return None;
    }
    let word = |at: Option<&char>| at.is_some_and(|c| c.is_alphanumeric() || *c == '_');

    (0..=text.len() - wanted.len()).find_map(|from| {
        let to = from + wanted.len();
        let matched = text[from..to]
            .iter()
            .zip(&wanted)
            .all(|(have, want)| folded(*have, case_sensitive) == *want);
        let apart = !whole_word || (!word(from.checked_sub(1).and_then(|at| text.get(at))) && !word(text.get(to)));

        (matched && apart).then_some((from, to))
    })
}

fn fragment(text: &[char], from: usize, to: usize) -> Fragment {
    let start = from.saturating_sub(AROUND);
    let end = text.len().min(to + AROUND);
    let cut = |part: &[char]| {
        part.iter()
            .map(|c| if c.is_whitespace() { ' ' } else { *c })
            .collect::<String>()
    };

    Fragment {
        before: cut(&text[start..from]),
        found: cut(&text[from..to]),
        after: cut(&text[to..end]),
    }
}

fn whole(found: String) -> Fragment {
    Fragment {
        found,
        ..Fragment::default()
    }
}

/// Where `rule` fits the post, leaving aside its exception and the feeds it rests in.
pub fn fit(rule: &Rule, subject: &Subject) -> Option<Fragment> {
    match rule.kind.as_str() {
        "word" => {
            let texts: Vec<&String> = match (rule.title, rule.include_quotes) {
                (true, _) => vec![&subject.title],
                (false, true) => subject.texts.iter().chain(&subject.quotes).collect(),
                (false, false) => subject.texts.iter().collect(),
            };
            texts.into_iter().find_map(|text| {
                let text: Vec<char> = text.chars().collect();

                rule.terms.iter().find_map(|term| {
                    place(&text, term, rule.case_sensitive, rule.whole_word).map(|(from, to)| fragment(&text, from, to))
                })
            })
        }
        "gallery" => (subject.pictures > rule.limit).then(|| whole(subject.pictures.to_string())),
        "attachments" => (subject.pictures > 0).then(|| whole(subject.pictures.to_string())),
        "domain" => {
            let domain = rule.terms.first()?;

            subject
                .hosts
                .iter()
                .find(|host| under(host, domain))
                .map(|host| whole(host.clone()))
        }
        _ => None,
    }
}

/// The first rule that fits the post in `tab`.
pub fn decide<'a>(rules: &'a [Rule], tab: Tab, subject: &Subject) -> Option<(&'a Rule, Fragment)> {
    rules
        .iter()
        .filter(|rule| !rule.paused.iter().any(|paused| paused == tab.as_str()))
        .filter(|rule| rule.except != Some(subject.author))
        .find_map(|rule| fit(rule, subject).map(|fragment| (rule, fragment)))
}

fn hosts(blocks: &[Block], card: Option<&str>) -> Vec<String> {
    let mut found: Vec<String> = card.and_then(host).into_iter().collect();
    for (text, marks) in content::marked(blocks) {
        found.extend(
            marks
                .iter()
                .filter(|mark| mark.kind == MarkKind::Link)
                .filter_map(|mark| mark.href.as_deref().and_then(host)),
        );
        // An address written out without being made a link.
        found.extend(
            text.split_whitespace()
                .filter(|word| word.starts_with("http://") || word.starts_with("https://"))
                .filter_map(host),
        );
    }

    found
}

fn subject(post: &Post, blocks: &[Block], pictures: i64) -> Subject {
    let mut found = Subject {
        post: post.id,
        author: post.author_id,
        pictures,
        hosts: hosts(blocks, post.canonical_url.as_deref()),
        ..Subject::default()
    };
    for block in content::walk(blocks) {
        match block {
            Block::Quote { text, source, .. } => {
                found.quotes.push(text.clone());
                found.quotes.extend(source.clone());
            }
            Block::Image { caption, .. } => found.texts.extend(caption.clone()),
            other => {
                if let Block::Heading { text, .. } = other
                    && found.title.is_empty()
                {
                    found.title.clone_from(text);
                }
                found.texts.extend(other.texts().into_iter().map(str::to_owned));
            }
        }
    }

    found
}

/// What the rules look at, for each of `posts`, as `viewer` gets their words.
pub async fn subjects(viewer: u64, posts: &[Post]) -> laravel::Result<Vec<Subject>> {
    let blocked = blocking::involves(viewer).await?;
    let revisions: Vec<u64> = posts.iter().filter_map(|post| post.current_revision_id).collect();
    let blocks: HashMap<u64, Vec<Block>> = PostRevision::query()
        .filter(PostRevision::id.is_in(revisions))
        .get()
        .await?
        .iter()
        .map(|revision| (revision.id, revisions::parse(revision)))
        .collect();
    let mut pictures: HashMap<u64, i64> = HashMap::new();
    for attachment in PostAttachment::query()
        .filter(PostAttachment::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .get()
        .await?
        .iter()
    {
        *pictures.entry(attachment.post_id).or_default() += 1;
    }

    let mut found = Vec::new();
    for post in posts {
        let mut shown = post
            .current_revision_id
            .and_then(|id| blocks.get(&id))
            .cloned()
            .unwrap_or_default();
        // A name a block hides is not matched, marked or quoted.
        if blocked {
            shown = mentions::project(post, Some(viewer), false, shown).await?;
        }
        found.push(subject(post, &shown, pictures.get(&post.id).copied().unwrap_or(0)));
    }

    Ok(found)
}

/// The rules that hold today, in their order.
pub async fn active(reader: u64) -> laravel::Result<Vec<Rule>> {
    holding(reader, enabled(reader).await?).await
}

/// [`active`] for reading the feed, with the switched-on rules as they are cached.
pub async fn cached_active(reader: u64) -> laravel::Result<Vec<Rule>> {
    let sources = [Source::Own(reader)];
    let rules = shared::remember(reader, "feed-rules", &sources, shared::CHOICES_MINUTES, || {
        enabled(reader)
    })
    .await?;

    holding(reader, rules).await
}

async fn enabled(reader: u64) -> laravel::Result<Vec<Rule>> {
    Ok(stored(reader)
        .await?
        .iter()
        .filter(|row| row.enabled)
        .map(Rule::from)
        .collect())
}

/// Those of `rules` whose time is not over in the reader's day.
async fn holding(reader: u64, rules: Vec<Rule>) -> laravel::Result<Vec<Rule>> {
    if rules.is_empty() {
        return Ok(rules);
    }
    let day = today(reader).await?;

    Ok(rules
        .into_iter()
        .filter(|rule| rule.until.is_none_or(|until| until >= day))
        .collect())
}

/// All the reader's rules, in their order.
pub async fn stored(reader: u64) -> laravel::Result<Vec<FeedRule>> {
    Ok(FeedRule::query()
        .filter(FeedRule::user_id.eq(reader))
        .order_by(FeedRule::position)
        .order_by(FeedRule::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// The verdicts that hold for one reader now.
#[derive(Clone, Debug)]
pub struct Verdicts {
    viewer: u64,
    digest: String,
}

fn column(tab: Tab) -> &'static str {
    match tab {
        Tab::All => "feed_verdicts.all_rule",
        Tab::Following => "feed_verdicts.following_rule",
        Tab::Close => "feed_verdicts.close_rule",
        Tab::Faves => "feed_verdicts.faves_rule",
        Tab::Set => "feed_verdicts.set_rule",
    }
}

impl Verdicts {
    fn kept(&self) -> Condition {
        col("feed_verdicts.user_id").eq(self.viewer) & col("feed_verdicts.digest").eq(self.digest.clone())
    }

    /// The posts the rules keep out of `tab`.
    pub fn hidden(&self, tab: Tab) -> db::Builder {
        db::table("feed_verdicts")
            .select(["post_id"])
            .filter(self.kept() & col(column(tab)).is_not_null())
    }

    /// Which rule keeps each of `posts` out of `tab`.
    pub async fn reasons(&self, tab: Tab, posts: &[u64]) -> laravel::Result<HashMap<u64, u64>> {
        Ok(FeedVerdict::query()
            .filter(self.kept() & col("feed_verdicts.post_id").is_in(posts.to_vec()) & col(column(tab)).is_not_null())
            .get()
            .await?
            .iter()
            .filter_map(|row| {
                let rule = match tab {
                    Tab::All => row.all_rule,
                    Tab::Following => row.following_rule,
                    Tab::Close => row.close_rule,
                    Tab::Faves => row.faves_rule,
                    Tab::Set => row.set_rule,
                };

                Some((row.post_id, u64::try_from(rule?).ok()?))
            })
            .collect())
    }
}

/// Changes with the rules that hold and with the people a block keeps from the reader, whose
/// names no rule then sees.
async fn digest(viewer: u64, rules: &[Rule]) -> laravel::Result<String> {
    let mut blocked = Vec::new();
    if blocking::involves(viewer).await? {
        let (mine, theirs) = blocking::hidden_from(viewer);
        blocked = User::query()
            .filter(col("users.id").is_in(mine) | col("users.id").is_in(theirs))
            .order_by(User::id)
            .get()
            .await?
            .iter()
            .map(|user| user.id)
            .collect();
    }

    Ok(Sha256::digest(format!("{rules:?}|{blocked:?}"))
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Forgets what was decided about a post: its words may be others now.
pub async fn forget(post: u64) -> laravel::Result<()> {
    FeedVerdict::query()
        .filter(FeedVerdict::post_id.eq(post))
        .delete()
        .await?;

    Ok(())
}

/// Sees to it that every post `within` lets through has its verdict, and gives the way to
/// them; nothing where no rule hides anything. Each post is looked at once for the rules as
/// they are: only those new since, or changed since, are looked at again.
pub async fn sift(viewer: u64, rules: &[Rule], within: impl Fn() -> Condition) -> laravel::Result<Option<Verdicts>> {
    if rules.iter().all(|rule| rule.keep) {
        return Ok(None);
    }
    let verdicts = Verdicts {
        viewer,
        digest: digest(viewer, rules).await?,
    };
    let mut below = None;
    loop {
        let decided = db::table("feed_verdicts").select(["post_id"]).filter(verdicts.kept());
        let mut wanted = within() & !col("posts.id").is_in(decided);
        if let Some(id) = below {
            wanted &= col("posts.id").lt(id);
        }
        let batch: Vec<Post> = Post::query()
            .filter(wanted)
            .order_by(Post::id.desc())
            .limit(BATCH)
            .get()
            .await?
            .into_iter()
            .collect();
        if batch.is_empty() {
            break;
        }
        let rows: Vec<_> = subjects(viewer, &batch)
            .await?
            .iter()
            .map(|subject| {
                let [all, following, close, faves, set] = [Tab::All, Tab::Following, Tab::Close, Tab::Faves, Tab::Set]
                    .map(|tab| {
                        decide(rules, tab, subject)
                            .filter(|(rule, _)| !rule.keep)
                            .and_then(|(rule, _)| i64::try_from(rule.id).ok())
                    });

                row!(FeedVerdict {
                    user_id: viewer,
                    post_id: subject.post,
                    digest: verdicts.digest.clone(),
                    all_rule: all,
                    following_rule: following,
                    close_rule: close,
                    faves_rule: faves,
                    set_rule: set,
                })
            })
            .collect();
        FeedVerdict::upsert(
            rows,
            [FeedVerdict::user_id, FeedVerdict::post_id],
            (
                FeedVerdict::digest,
                FeedVerdict::all_rule,
                FeedVerdict::following_rule,
                FeedVerdict::close_rule,
                FeedVerdict::faves_rule,
                FeedVerdict::set_rule,
            ),
        )
        .await?;
        below = batch.last().map(|post| post.id);
        if (batch.len() as u64) < BATCH {
            break;
        }
    }

    Ok(Some(verdicts))
}

/// A rule as a form sends it.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub kind: String,
    pub value: String,
    pub action: String,
    pub field: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub include_quotes: bool,
    pub except_author: Option<u64>,
    /// `YYYY-MM-DD`, or empty for no end.
    pub until: String,
    pub paused_tabs: Vec<String>,
    pub enabled: bool,
}

/// Why a rule was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Kind,
    Value,
    Action,
    Field,
    Author,
    Until,
    Tab,
    TooMany,
}

/// A draft with every value checked and written one way.
#[derive(Clone, Debug)]
struct Checked {
    kind: String,
    value: String,
    action: String,
    field: String,
    case_sensitive: bool,
    whole_word: bool,
    include_quotes: bool,
    except_author: Option<u64>,
    until: Option<Date>,
    paused_tabs: String,
    enabled: bool,
}

impl Checked {
    fn rule(&self) -> Rule {
        Rule {
            id: 0,
            kind: self.kind.clone(),
            terms: self.value.lines().map(str::to_owned).collect(),
            limit: self.value.parse().unwrap_or(i64::MAX),
            keep: self.action == "keep",
            title: self.field == "title",
            case_sensitive: self.case_sensitive,
            whole_word: self.whole_word,
            include_quotes: self.include_quotes,
            except: self.except_author,
            until: self.until,
            paused: paused_in(&self.paused_tabs),
        }
    }
}

/// The words of a dictionary, one per line, spaces tidied and none twice.
fn terms(value: &str) -> Option<String> {
    let mut found: Vec<String> = Vec::new();
    for line in value.lines() {
        let term = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if term.chars().count() > MAX_TERM {
            return None;
        }
        if !term.is_empty() && !found.contains(&term) {
            found.push(term);
        }
    }

    (!found.is_empty() && found.len() <= MAX_TERMS).then(|| found.join("\n"))
}

/// `spared` is the author the rule already leaves alone, who stays allowed.
async fn check(reader: u64, draft: Draft, spared: Option<u64>) -> laravel::Result<Result<Checked, Refused>> {
    let kind = draft.kind.as_str();
    if !KINDS.contains(&kind) {
        return Ok(Err(Refused::Kind));
    }
    if !ACTIONS.contains(&draft.action.as_str()) {
        return Ok(Err(Refused::Action));
    }
    let word = kind == "word";
    if word && !FIELDS.contains(&draft.field.as_str()) {
        return Ok(Err(Refused::Field));
    }
    let value = match kind {
        "word" => terms(&draft.value),
        "gallery" => draft
            .value
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|limit| GALLERY_OVER.contains(limit))
            .map(|limit| limit.to_string()),
        "domain" => host(&draft.value),
        _ => Some(String::new()),
    };
    let Some(value) = value else {
        return Ok(Err(Refused::Value));
    };
    if let Some(author) = draft.except_author
        && spared != Some(author)
    {
        // Somebody the reader has to do with: anybody else is the same as no account.
        if !known_authors(reader).await?.iter().any(|person| person.id == author) {
            return Ok(Err(Refused::Author));
        }
    }
    let until = match draft.until.trim() {
        "" => None,
        text => match text.parse::<Date>() {
            Ok(until) if until >= today(reader).await? => Some(until),
            _ => return Ok(Err(Refused::Until)),
        },
    };
    if draft.paused_tabs.iter().any(|tab| Tab::parse(tab).is_none()) {
        return Ok(Err(Refused::Tab));
    }
    let paused: Vec<&str> = Tab::EVERY
        .iter()
        .map(|tab| tab.as_str())
        .filter(|tab| draft.paused_tabs.iter().any(|paused| paused == tab))
        .collect();

    Ok(Ok(Checked {
        kind: draft.kind.clone(),
        value,
        action: draft.action,
        field: if word { draft.field } else { "body".to_owned() },
        case_sensitive: word && draft.case_sensitive,
        whole_word: word && draft.whole_word,
        include_quotes: word && draft.include_quotes,
        except_author: draft.except_author,
        until,
        paused_tabs: serde_json::to_string(&paused)?,
        enabled: draft.enabled,
    }))
}

/// The followed authors and favourites a rule can leave alone.
pub async fn known_authors(reader: u64) -> laravel::Result<Vec<PersonSummary>> {
    let mut follows = crate::domain::follows::reaching(reader).await?;
    follows.sort_by_key(|row| if row.fave_rank > 0 { row.fave_rank } else { i64::MAX });
    let ids: Vec<u64> = follows.iter().map(|row| row.followed_id).collect();

    friends::summaries(reader, &ids).await
}

async fn own(reader: u64, id: u64) -> laravel::Result<Option<FeedRule>> {
    FeedRule::first_where(FeedRule::id.eq(id) & FeedRule::user_id.eq(reader)).await
}

fn matching(reader: u64, checked: &Checked) -> Condition {
    FeedRule::user_id.eq(reader)
        & col("feed_rules.kind").eq(checked.kind.clone())
        & col("feed_rules.value").eq(checked.value.clone())
        & col("feed_rules.field").eq(checked.field.clone())
        & col("feed_rules.action").eq(checked.action.clone())
}

async fn write(row: &mut FeedRule, checked: &Checked) -> laravel::Result<()> {
    update!(row {
        kind: checked.kind.clone(),
        value: checked.value.clone(),
        action: checked.action.clone(),
        field: checked.field.clone(),
        case_sensitive: checked.case_sensitive,
        whole_word: checked.whole_word,
        include_quotes: checked.include_quotes,
        except_author_id: checked.except_author,
        active_until: checked.until,
        paused_tabs: checked.paused_tabs.clone(),
        enabled: checked.enabled,
    })
    .await?;

    Ok(())
}

/// Adds a rule below the others. The same words for the same thing are one rule: sent again,
/// it takes the new options and keeps its place.
pub async fn add(reader: u64, draft: Draft) -> laravel::Result<Result<(), Refused>> {
    shared::then_changed(Source::Own(reader), async {
        let checked = match check(reader, draft, None).await? {
            Ok(checked) => checked,
            Err(refused) => return Ok(Err(refused)),
        };
        let done = db::transaction(async |_| {
            if let Some(mut same) = FeedRule::first_where(matching(reader, &checked)).await? {
                write(&mut same, &checked).await?;
                return Ok(Ok(()));
            }
            let rules = stored(reader).await?;
            if rules.len() as u64 >= MAX_RULES {
                return Ok(Err(Refused::TooMany));
            }
            create!(FeedRule {
                user_id: reader,
                kind: checked.kind.clone(),
                value: checked.value.clone(),
                action: checked.action.clone(),
                field: checked.field.clone(),
                case_sensitive: checked.case_sensitive,
                whole_word: checked.whole_word,
                include_quotes: checked.include_quotes,
                except_author_id: checked.except_author,
                active_until: checked.until,
                position: rules.last().map_or(1, |rule| rule.position + 1),
                paused_tabs: checked.paused_tabs.clone(),
                enabled: checked.enabled,
            })
            .await?;

            Ok(Ok(()))
        })
        .await;
        match done {
            // The same button pressed twice at once.
            Err(error) if db::is_unique_violation(&error) => Ok(Ok(())),
            other => other,
        }
    })
    .await
}

/// Changes one rule. `None` where the reader has no such rule.
pub async fn change(reader: u64, id: u64, draft: Draft) -> laravel::Result<Option<Result<(), Refused>>> {
    shared::then_changed(Source::Own(reader), async {
        let Some(held) = own(reader, id).await? else {
            return Ok(None);
        };
        let checked = match check(reader, draft, held.except_author_id).await? {
            Ok(checked) => checked,
            Err(refused) => return Ok(Some(Err(refused))),
        };
        db::transaction(async |_| {
            let Some(mut row) = own(reader, id).await? else {
                return Ok(None);
            };
            // Changed into another of the reader's rules: the two are one.
            if let Some(same) = FeedRule::first_where(matching(reader, &checked)).await?
                && same.id != id
            {
                same.delete().await?;
            }
            write(&mut row, &checked).await?;

            Ok(Some(Ok(())))
        })
        .await
    })
    .await
}

/// `false` where the reader has no such rule.
pub async fn remove(reader: u64, id: u64) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(reader), async {
        let Some(row) = own(reader, id).await? else {
            return Ok(false);
        };
        row.delete().await?;

        Ok(true)
    })
    .await
}

/// Puts the rules in this order. `false`, and nothing changed, unless these are the reader's
/// rules, each once.
pub async fn reorder(reader: u64, ids: &[u64]) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(reader), async {
        db::transaction(async |_| {
            let rules = stored(reader).await?;
            let complete = ids.len() == rules.len() && rules.iter().all(|rule| ids.contains(&rule.id));
            if !complete {
                return Ok(false);
            }
            for mut rule in rules {
                let at = ids.iter().position(|id| *id == rule.id).map_or(0, |at| at as i64 + 1);
                if rule.position != at {
                    update!(rule { position: at }).await?;
                }
            }

            Ok(true)
        })
        .await
    })
    .await
}

type Shape = (
    String,
    String,
    bool,
    bool,
    bool,
    Option<u64>,
    Option<Date>,
    String,
    bool,
);

/// What must be the same for two word rules to become one.
fn shape(rule: &FeedRule) -> Shape {
    (
        rule.action.clone(),
        rule.field.clone(),
        rule.case_sensitive,
        rule.whole_word,
        rule.include_quotes,
        rule.except_author_id,
        rule.active_until,
        rule.paused_tabs.clone(),
        rule.enabled,
    )
}

/// Groups of word rules that differ in their words alone and fit in one. A rule that does the
/// opposite ends a group: the first rule that fits decides, so words moved above it would win
/// where they lost before.
pub fn mergeable(rules: &[FeedRule]) -> Vec<Vec<u64>> {
    let mut groups: Vec<(Shape, bool, Vec<&FeedRule>)> = Vec::new();
    for rule in rules {
        if rule.enabled {
            for (of, open, _) in &mut groups {
                *open &= of.0 == rule.action;
            }
        }
        if rule.kind != "word" {
            continue;
        }
        match groups.iter_mut().find(|(of, open, _)| *open && *of == shape(rule)) {
            Some((_, _, group)) => group.push(rule),
            None => groups.push((shape(rule), true, vec![rule])),
        }
    }

    groups
        .into_iter()
        .map(|(_, _, group)| group)
        .filter(|group| group.len() > 1)
        .filter(|group| {
            let words: Vec<&str> = group.iter().map(|rule| rule.value.as_str()).collect();
            terms(&words.join("\n")).is_some()
        })
        .map(|group| group.iter().map(|rule| rule.id).collect())
        .collect()
}

/// Makes one rule of these, in the place of the first. `false` where they are not the
/// reader's word rules of one kind.
pub async fn merge(reader: u64, ids: &[u64]) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(reader), async {
        db::transaction(async |_| {
            let rules = stored(reader).await?;
            // Only what is offered: rules with one of the opposite action between them stay apart.
            let offered = mergeable(&rules)
                .iter()
                .any(|group| ids.iter().all(|id| group.contains(id)));
            let chosen: Vec<FeedRule> = rules.into_iter().filter(|rule| ids.contains(&rule.id)).collect();
            let same = offered && chosen.len() > 1 && chosen.len() == ids.len();
            let words: Vec<&str> = chosen.iter().map(|rule| rule.value.as_str()).collect();
            let Some(value) = terms(&words.join("\n")).filter(|_| same) else {
                return Ok(false);
            };
            let mut chosen = chosen.into_iter();
            let Some(mut first) = chosen.next() else {
                return Ok(false);
            };
            for rule in chosen {
                rule.delete().await?;
            }
            update!(first { value: value }).await?;

            Ok(true)
        })
        .await
    })
    .await
}

/// Two rules that get in each other's way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// `duplicate`, `contradicts`, `covered` or `shadowed`.
    pub kind: &'static str,
    /// The rule that adds nothing.
    pub rule: u64,
    /// The one that makes it so.
    pub with: u64,
}

/// Whether `wider` fits every post `narrower` fits, wherever and whenever that one holds.
fn covers(wider: &Rule, narrower: &Rule) -> bool {
    let holds = wider.kind == narrower.kind
        && (wider.except.is_none() || wider.except == narrower.except)
        && wider.paused.iter().all(|tab| narrower.paused.contains(tab))
        && wider
            .until
            .is_none_or(|until| narrower.until.is_some_and(|other| other <= until));

    holds
        && match wider.kind.as_str() {
            "word" => {
                (!wider.title || narrower.title)
                    && (!wider.case_sensitive || narrower.case_sensitive)
                    && (!wider.whole_word || narrower.whole_word)
                    && (wider.include_quotes || !narrower.include_quotes)
                    && narrower.terms.iter().all(|term| {
                        let text: Vec<char> = term.chars().collect();

                        wider
                            .terms
                            .iter()
                            .any(|word| place(&text, word, wider.case_sensitive, wider.whole_word).is_some())
                    })
            }
            "gallery" => wider.limit <= narrower.limit,
            "attachments" => true,
            "domain" => wider
                .terms
                .first()
                .zip(narrower.terms.first())
                .is_some_and(|(domain, host)| under(host, domain)),
            _ => false,
        }
}

/// The rules that never matter, in the order they are tried.
pub fn conflicts(rules: &[Rule]) -> Vec<Conflict> {
    let mut found = Vec::new();
    for (at, first) in rules.iter().enumerate() {
        for (later, second) in rules.iter().enumerate().skip(at + 1) {
            let same = first.keep == second.keep;
            // Where a rule in between does the opposite, the earlier one still decides some
            // posts before that one can.
            let apart = || rules[at + 1..later].iter().all(|between| between.keep == first.keep);
            let (down, up) = (covers(first, second), covers(second, first));
            let kind = match (down, up) {
                (true, true) if same => "duplicate",
                (true, true) => "contradicts",
                (true, false) if same => "covered",
                (true, false) => "shadowed",
                (false, true) if same && apart() => "covered",
                _ => continue,
            };
            let (rule, with) = if down {
                (second.id, first.id)
            } else {
                (first.id, second.id)
            };
            found.push(Conflict { kind, rule, with });
        }
    }

    found
}

/// One post a rule fits, with where it does.
#[derive(Debug, Serialize)]
pub struct Sample {
    pub id: String,
    pub author: PersonSummary,
    pub excerpt: String,
    pub fragment: Fragment,
}

#[derive(Debug, Serialize)]
pub struct Trial {
    /// The posts looked through.
    pub checked: usize,
    /// How many of them the rule fits.
    pub count: usize,
    pub samples: Vec<Sample>,
}

/// Tries a rule on the newest posts the reader's feed holds without any rule. What a rule in
/// force keeps is left out of what a hiding rule fits. Nothing is saved.
pub async fn try_out(reader: u64, draft: Draft) -> laravel::Result<Result<Trial, Refused>> {
    try_changed(reader, draft, None).await
}

/// The same for a change of the rule `changed`, which keeps its place: only the rules before
/// it decide ahead of it. A new rule comes after all of them.
pub async fn try_changed(reader: u64, draft: Draft, changed: Option<u64>) -> laravel::Result<Result<Trial, Refused>> {
    // A rule being changed may spare somebody no longer followed.
    let spared = match draft.except_author {
        Some(author) => stored(reader)
            .await?
            .iter()
            .find_map(|rule| rule.except_author_id.filter(|id| *id == author)),
        None => None,
    };
    let rule = match check(reader, draft, spared).await? {
        Ok(checked) => checked.rule(),
        Err(refused) => return Ok(Err(refused)),
    };
    let keeping: Vec<Rule> = match rule.keep {
        true => Vec::new(),
        false => active(reader)
            .await?
            .into_iter()
            .take_while(|rule| Some(rule.id) != changed)
            .filter(|rule| rule.keep)
            .collect(),
    };
    let scope = super::scope::Scope::with_rules(reader, false).await?;
    let posts: Vec<Post> = Post::query()
        .filter(
            window::readable(reader, now())
                & scope.sources(Tab::All)
                & scope.allowed(Tab::All)
                & col("posts.author_id").ne(reader),
        )
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(TRIED)
        .get()
        .await?
        .into_iter()
        .collect();
    let mut count = 0;
    let mut samples = Vec::new();
    for (post, subject) in posts.iter().zip(subjects(reader, &posts).await?) {
        if rule.except == Some(subject.author) || decide(&keeping, Tab::All, &subject).is_some() {
            continue;
        }
        let Some(fragment) = fit(&rule, &subject) else {
            continue;
        };
        count += 1;
        if samples.len() < SAMPLES
            && let Some(author) = friends::summary(reader, post.author_id).await?
        {
            samples.push(Sample {
                id: post.public_id.clone(),
                author,
                excerpt: list::excerpt(&mentions::words(post, reader).await?),
                fragment,
            });
        }
    }

    Ok(Ok(Trial {
        checked: posts.len(),
        count,
        samples,
    }))
}
