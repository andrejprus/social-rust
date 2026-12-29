//! What a post is made of: typed blocks, never markup. The server rebuilds them from what was
//! sent, so only what is listed here can ever be stored.
//!
//! Formatting is a list of marks over a block's text. Their ends count UTF-16 units, the way
//! the browser counts.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

use crate::models::PostFormat;

/// More blocks than this in one post are refused, nested ones included.
pub const MAX_BLOCKS: usize = 200;
pub const MAX_ITEMS: usize = 200;
pub const MAX_MARKS: usize = 500;
pub const MAX_ALT: usize = 300;
pub const MAX_CAPTION: usize = 300;
pub const MAX_SOURCE: usize = 200;
/// Only a text up to this many characters can be centred.
pub const MAX_CENTERED: usize = 200;
pub const MAX_DEPTH: u8 = 3;
pub const MAX_QUESTION: usize = 200;
pub const MAX_HINT: usize = 200;
pub const MAX_OPTION: usize = 100;
pub const MAX_OPTIONS: usize = 20;
/// The widest scale offered: every step is a button of its own.
pub const MAX_SCALE_STEPS: i64 = 10;
const MAX_SCALE: i64 = 100;
const MAX_QUORUM: u32 = 100_000;
/// A poll is open for a year at most.
pub const MAX_POLL_HOURS: u32 = 24 * 366;
const MAX_HREF: usize = 2000;
const MAX_KEY: usize = 32;

/// The languages a piece of code can be coloured as.
pub const CODE_LANGUAGES: [&str; 10] = [
    "plaintext",
    "bash",
    "css",
    "javascript",
    "json",
    "python",
    "rust",
    "sql",
    "typescript",
    "xml",
];

/// Which blocks a post itself may hold, and which a column may.
pub const ROOT_BLOCKS: [&str; 10] = [
    "paragraph",
    "heading",
    "quote",
    "list",
    "code",
    "divider",
    "card",
    "columns",
    "image",
    "poll",
];
pub const COLUMN_BLOCKS: [&str; 6] = ["paragraph", "heading", "quote", "list", "card", "image"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    Bold,
    Italic,
    Strike,
    Highlight,
    Code,
    Link,
    /// A person named in the text. The words are the name as it was written.
    Mention,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    #[serde(rename = "type")]
    pub kind: MarkKind,
    pub from: usize,
    pub to: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// Who a mention means. Known to the author alone: readers get `seen` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<u64>,
    /// Filled in when a post is shown; never stored and never taken from a request.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Box<Seen>>,
}

/// What one reader is shown about a mention.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    /// The person's page, where the name is a link for this reader.
    pub href: Option<String>,
    /// Why it is none: `pending`, `declined` or `unavailable`. Told to the author and to
    /// the person meant.
    pub reason: Option<&'static str>,
    /// The reader is the person meant.
    pub me: bool,
    /// The person's name now, where it changed since it was written.
    pub renamed: Option<String>,
    /// Names the mention to whoever may act on it.
    pub key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListStyle {
    Bullet,
    Ordered,
    Check,
}

/// One line of a list. Nesting is a depth, not a list inside a list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub depth: u8,
    #[serde(default)]
    pub checked: bool,
}

/// The widths of the columns towards each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ratio {
    #[default]
    Even,
    FirstWide,
    LastWide,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Column {
    #[serde(default)]
    pub blocks: Vec<Block>,
}

/// Where a shown picture is found. Never stored: it is filled in when the post is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureFile {
    pub url: String,
    pub width: i64,
    pub height: i64,
}

fn first() -> u32 {
    1
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PollMode {
    #[default]
    Single,
    Multiple,
    Ranked,
    /// Every option is rated from the lowest to the highest step.
    Scale,
}

/// One answer on offer. Its key stays when its words or its place change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollChoice {
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<u64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub alt: String,
    #[serde(flatten)]
    pub file: Option<PictureFile>,
}

/// A question with answers to choose from. The votes are kept apart, in their own tables.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Poll {
    #[serde(default)]
    pub question: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(default)]
    pub mode: PollMode,
    /// The most answers one person picks or ranks; all of them where none is named.
    #[serde(default)]
    pub max_choices: Option<u32>,
    #[serde(default)]
    pub scale_min: i64,
    #[serde(default)]
    pub scale_max: i64,
    #[serde(default)]
    pub options: Vec<PollChoice>,
    /// How long after publication votes are taken; without end where none is named.
    #[serde(default)]
    pub closes_in_hours: Option<u32>,
    #[serde(default)]
    pub allow_additions: bool,
    #[serde(default)]
    pub hide_until_closed: bool,
    /// How many people have to take part for the result to count.
    #[serde(default)]
    pub quorum: Option<u32>,
    /// The votes as one reader may see them, filled in when a post is shown.
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub state: Option<Box<super::polls::State>>,
}

/// Wordings that differ only in letter case or spacing are one answer.
pub fn normalized(label: &str) -> String {
    label.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Paragraph {
        key: String,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        align: Option<Align>,
    },
    Heading {
        key: String,
        level: u8,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
    },
    Quote {
        key: String,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
        /// Who said it, apart from what was said.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    List {
        key: String,
        style: ListStyle,
        #[serde(default = "first")]
        start: u32,
        /// Numbering goes on from the numbered list before this one.
        #[serde(default)]
        continues: bool,
        items: Vec<Item>,
    },
    Code {
        key: String,
        #[serde(default)]
        language: String,
        #[serde(default)]
        line_numbers: bool,
        text: String,
    },
    Divider {
        key: String,
    },
    Card {
        key: String,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
    },
    Columns {
        key: String,
        #[serde(default)]
        ratio: Ratio,
        /// The order in which the columns are read on a phone, as their positions.
        #[serde(default)]
        mobile_order: Vec<u8>,
        columns: Vec<Column>,
    },
    /// A picture of the post's author, named by its media asset. Its description and caption
    /// are part of the block, so they go wherever it goes.
    Image {
        key: String,
        media: u64,
        alt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        /// The cover across the whole width: only the first block can be one.
        #[serde(default)]
        full_width: bool,
        #[serde(flatten)]
        file: Option<PictureFile>,
    },
    Poll {
        key: String,
        #[serde(flatten)]
        poll: Box<Poll>,
    },
}

impl Block {
    pub fn key(&self) -> &str {
        match self {
            Self::Paragraph { key, .. }
            | Self::Heading { key, .. }
            | Self::Quote { key, .. }
            | Self::List { key, .. }
            | Self::Code { key, .. }
            | Self::Divider { key }
            | Self::Card { key, .. }
            | Self::Columns { key, .. }
            | Self::Image { key, .. }
            | Self::Poll { key, .. } => key,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Paragraph { .. } => "paragraph",
            Self::Heading { .. } => "heading",
            Self::Quote { .. } => "quote",
            Self::List { .. } => "list",
            Self::Code { .. } => "code",
            Self::Divider { .. } => "divider",
            Self::Card { .. } => "card",
            Self::Columns { .. } => "columns",
            Self::Image { .. } => "image",
            Self::Poll { .. } => "poll",
        }
    }

    /// The words of this block alone, without those of blocks inside it.
    pub(crate) fn texts(&self) -> Vec<&str> {
        match self {
            Self::Paragraph { text, .. }
            | Self::Heading { text, .. }
            | Self::Code { text, .. }
            | Self::Card { text, .. } => vec![text],
            Self::Quote { text, source, .. } => {
                [Some(text.as_str()), source.as_deref()].into_iter().flatten().collect()
            }
            Self::List { items, .. } => items.iter().map(|item| item.text.as_str()).collect(),
            Self::Divider { .. } | Self::Columns { .. } | Self::Image { .. } => Vec::new(),
            Self::Poll { poll, .. } => [Some(poll.question.as_str()), poll.hint.as_deref()]
                .into_iter()
                .flatten()
                .chain(poll.options.iter().map(|option| option.label.as_str()))
                .filter(|text| !text.is_empty())
                .collect(),
        }
    }
}

/// Every block of the post, those inside columns after their columns, in reading order.
pub fn walk(blocks: &[Block]) -> Vec<&Block> {
    let mut all = Vec::new();
    for block in blocks {
        all.push(block);
        if let Block::Columns { columns, .. } = block {
            for column in columns {
                all.extend(walk(&column.blocks));
            }
        }
    }

    all
}

/// Every text that can hold marks, with its marks, in reading order.
pub fn marked(blocks: &[Block]) -> Vec<(&str, &[Mark])> {
    walk(blocks)
        .into_iter()
        .flat_map(|block| -> Vec<(&str, &[Mark])> {
            match block {
                Block::Paragraph { text, marks, .. }
                | Block::Heading { text, marks, .. }
                | Block::Quote { text, marks, .. }
                | Block::Card { text, marks, .. } => vec![(text, marks)],
                Block::List { items, .. } => items
                    .iter()
                    .map(|item| (item.text.as_str(), item.marks.as_slice()))
                    .collect(),
                _ => Vec::new(),
            }
        })
        .collect()
}

/// Changes every text that can hold marks, with its marks.
pub fn rewrite(blocks: &mut [Block], change: &mut dyn FnMut(&mut String, &mut Vec<Mark>)) {
    for block in blocks {
        match block {
            Block::Paragraph { text, marks, .. }
            | Block::Heading { text, marks, .. }
            | Block::Quote { text, marks, .. }
            | Block::Card { text, marks, .. } => change(text, marks),
            Block::List { items, .. } => {
                for item in items {
                    change(&mut item.text, &mut item.marks);
                }
            }
            Block::Columns { columns, .. } => {
                for column in columns {
                    rewrite(&mut column.blocks, change);
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentError {
    /// Nothing to publish.
    Empty,
    /// More visible characters than the limit; holds how many there are.
    TooLong(usize),
    TooManyBlocks,
    TooManyImages,
    /// A poll that cannot take votes yet.
    Poll(PollFault),
    /// An unknown or misplaced block, a repeated or malformed key, a link that is not to the
    /// web or to an address for mail, or an overlong description.
    Invalid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollFault {
    /// No question.
    Question,
    /// An answer without words.
    Label,
    /// Too few different answers.
    Options,
    /// More or fewer answers allowed per person than make sense.
    Most,
    /// A scale without two to ten steps.
    Scale,
    /// Results hidden until an end that never comes.
    Hidden,
}

/// The characters a reader sees: one for a letter with its accents or one emoji.
pub fn visible_length(text: &str) -> usize {
    text.graphemes(true).count()
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn unix(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// A line that holds nothing; a space that does not break counts as something.
fn blank(line: &str) -> bool {
    line.chars().all(|c| c.is_whitespace() && c != '\u{a0}')
}

/// Line endings made the same and blank lines at both ends removed, with the marks moved
/// along and kept inside what is left. Spaces that do not break are kept.
fn trimmed(text: &str, marks: Vec<Mark>) -> (String, Vec<Mark>) {
    let text = unix(text);
    let lines: Vec<&str> = text.split('\n').collect();
    let start = lines.iter().position(|line| !blank(line)).unwrap_or(lines.len());
    let end = lines.iter().rposition(|line| !blank(line)).map_or(start, |at| at + 1);
    let lead: usize = lines[..start].iter().map(|line| units(line) + 1).sum();
    let text = lines[start..end].join("\n");
    let length = units(&text);
    let mut marks: Vec<Mark> = marks
        .into_iter()
        .filter_map(|mut mark| {
            mark.from = mark.from.saturating_sub(lead).min(length);
            mark.to = mark.to.saturating_sub(lead).min(length);
            if mark.kind != MarkKind::Link {
                mark.href = None;
            }
            if mark.kind != MarkKind::Mention {
                mark.user = None;
            }
            mark.seen = None;
            (mark.from < mark.to).then_some(mark)
        })
        .collect();
    marks.sort_by_key(|mark| (mark.from, mark.to, mark.kind));
    marks.dedup();

    (text, marks)
}

fn line(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

/// A poll as it is stored: trimmed, without empty answers and without settings that its kind
/// of voting does not use. One that holds nothing is dropped.
fn tidy_poll(key: String, mut poll: Box<Poll>) -> Option<Block> {
    poll.question = poll.question.trim().to_owned();
    poll.hint = line(poll.hint.take());
    poll.options.retain_mut(|option| {
        option.label = option.label.trim().to_owned();
        option.alt = if option.media.is_some() {
            option.alt.trim().to_owned()
        } else {
            String::new()
        };
        option.file = None;
        !option.label.is_empty() || option.media.is_some()
    });
    if !matches!(poll.mode, PollMode::Multiple | PollMode::Ranked) {
        poll.max_choices = None;
    }
    if poll.mode != PollMode::Scale {
        poll.scale_min = 0;
        poll.scale_max = 0;
    }
    poll.state = None;
    (!poll.question.is_empty() || !poll.options.is_empty()).then_some(Block::Poll { key, poll })
}

/// One block as it is stored; an empty one is dropped, and columns that are left with less
/// than two hand their blocks to whatever holds them.
fn tidy(block: Block, cover: bool) -> Vec<Block> {
    let kept = match block {
        Block::Paragraph {
            key,
            text,
            marks,
            align,
        } => {
            let (text, marks) = trimmed(&text, marks);
            let align = align.filter(|_| visible_length(&text) <= MAX_CENTERED);
            (!text.is_empty()).then_some(Block::Paragraph {
                key,
                text,
                marks,
                align,
            })
        }
        Block::Heading {
            key,
            level,
            text,
            marks,
        } => {
            let (text, marks) = trimmed(&text, marks);
            (!text.is_empty()).then_some(Block::Heading {
                key,
                level,
                text,
                marks,
            })
        }
        Block::Quote {
            key,
            text,
            marks,
            source,
        } => {
            let (text, marks) = trimmed(&text, marks);
            let source = line(source);
            (!text.is_empty()).then_some(Block::Quote {
                key,
                text,
                marks,
                source,
            })
        }
        Block::List {
            key,
            style,
            start,
            continues,
            items,
        } => {
            let items: Vec<Item> = items
                .into_iter()
                .filter_map(|item| {
                    let (text, marks) = trimmed(&item.text, item.marks);
                    let checked = item.checked && style == ListStyle::Check;
                    (!text.is_empty()).then_some(Item {
                        text,
                        marks,
                        depth: item.depth,
                        checked,
                    })
                })
                .collect();
            let ordered = style == ListStyle::Ordered;
            (!items.is_empty()).then_some(Block::List {
                key,
                style,
                start: if ordered { start } else { 1 },
                continues: continues && ordered,
                items,
            })
        }
        // Code is left exactly as it was written; only the line endings are made the same.
        Block::Code {
            key,
            language,
            line_numbers,
            text,
        } => {
            let text = unix(&text);
            let language = if language.is_empty() {
                "plaintext".to_owned()
            } else {
                language
            };
            (!text.trim().is_empty()).then_some(Block::Code {
                key,
                language,
                line_numbers,
                text,
            })
        }
        Block::Divider { key } => Some(Block::Divider { key }),
        Block::Poll { key, poll } => tidy_poll(key, poll),
        Block::Card { key, text, marks } => {
            let (text, marks) = trimmed(&text, marks);
            (!text.is_empty()).then_some(Block::Card { key, text, marks })
        }
        Block::Columns {
            key,
            ratio,
            mobile_order,
            columns,
        } => return tidy_columns(key, ratio, mobile_order, columns),
        Block::Image {
            key,
            media,
            alt,
            caption,
            full_width,
            ..
        } => Some(Block::Image {
            key,
            media,
            alt: alt.trim().to_owned(),
            caption: line(caption),
            full_width: full_width && cover,
            file: None,
        }),
    };

    kept.into_iter().collect()
}

fn tidy_columns(key: String, ratio: Ratio, mobile_order: Vec<u8>, columns: Vec<Column>) -> Vec<Block> {
    let count = columns.len();
    let columns: Vec<Column> = columns
        .into_iter()
        .map(|column| Column {
            blocks: column.blocks.into_iter().flat_map(|block| tidy(block, false)).collect(),
        })
        .collect();
    let kept: Vec<usize> = (0..columns.len())
        .filter(|at| !columns[*at].blocks.is_empty())
        .collect();
    if kept.len() < 2 {
        return columns.into_iter().flat_map(|column| column.blocks).collect();
    }
    let identity = || (0..u8::try_from(kept.len()).unwrap_or(0)).collect::<Vec<u8>>();
    let mobile_order = if mobile_order.is_empty() {
        identity()
    } else if kept.len() == count {
        mobile_order
    } else {
        // The order of the columns that are left, numbered anew.
        let order: Vec<u8> = mobile_order
            .iter()
            .filter_map(|old| kept.iter().position(|at| *at == usize::from(*old)))
            .filter_map(|new| u8::try_from(new).ok())
            .collect();
        if order.len() == kept.len() { order } else { identity() }
    };
    let columns = columns.into_iter().filter(|column| !column.blocks.is_empty()).collect();

    vec![Block::Columns {
        key,
        ratio,
        mobile_order,
        columns,
    }]
}

/// Numbered lists that go on from the one before get their first number here.
fn number(blocks: &mut [Block], next: &mut u32) {
    for block in blocks {
        match block {
            Block::List {
                style: ListStyle::Ordered,
                start,
                continues,
                items,
                ..
            } => {
                if *continues {
                    *start = *next;
                }
                let top = items.iter().filter(|item| item.depth == 0).count();
                *next = start.saturating_add(u32::try_from(top).unwrap_or(0));
            }
            Block::Columns { columns, .. } => {
                for column in columns {
                    number(&mut column.blocks, next);
                }
            }
            _ => {}
        }
    }
}

/// The blocks as they are stored.
pub fn normalize(blocks: Vec<Block>) -> Vec<Block> {
    let mut kept: Vec<Block> = Vec::new();
    for block in blocks {
        let cover = kept.is_empty();
        kept.extend(tidy(block, cover));
    }
    number(&mut kept, &mut 1);

    kept
}

/// The words of the post alone, for search, previews and counting.
pub fn plain_text(blocks: &[Block]) -> String {
    walk(blocks)
        .into_iter()
        .map(|block| block.texts().join("\n"))
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn length(blocks: &[Block]) -> usize {
    walk(blocks)
        .into_iter()
        .flat_map(Block::texts)
        .map(visible_length)
        .sum()
}

pub fn media_of(blocks: &[Block]) -> Vec<u64> {
    walk(blocks)
        .into_iter()
        .flat_map(|block| match block {
            Block::Image { media, .. } => vec![*media],
            Block::Poll { poll, .. } => poll.options.iter().filter_map(|option| option.media).collect(),
            _ => Vec::new(),
        })
        .collect()
}

pub fn format(blocks: &[Block]) -> PostFormat {
    if blocks.iter().any(|block| matches!(block, Block::Poll { .. })) {
        return PostFormat::Poll;
    }
    let images = !media_of(blocks).is_empty();
    let words = walk(blocks).into_iter().any(|block| !block.texts().is_empty());

    match (words, images) {
        (true, true) => PostFormat::Mixed,
        (false, true) => PostFormat::Image,
        _ => PostFormat::Text,
    }
}

/// Only addresses of the web and of mail; anything that would run is refused.
fn linkable(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();

    href.len() <= MAX_HREF
        && !href.chars().any(|c| c.is_whitespace() || c.is_control())
        && ["http://", "https://", "mailto:"]
            .iter()
            .any(|scheme| lower.strip_prefix(scheme).is_some_and(|rest| !rest.is_empty()))
}

fn sound(marks: &[Mark], text: &str) -> bool {
    let length = units(text);

    marks.len() <= MAX_MARKS
        && marks.iter().all(|mark| {
            mark.from < mark.to
                && mark.to <= length
                && match (mark.kind, &mark.href) {
                    (MarkKind::Link, Some(href)) => linkable(href) && mark.user.is_none(),
                    (MarkKind::Link, None) => false,
                    (MarkKind::Mention, href) => href.is_none() && mark.user.is_some_and(|user| user > 0),
                    (_, href) => href.is_none() && mark.user.is_none(),
                }
        })
}

/// Whether a block is well formed by itself.
fn well_formed(block: &Block) -> bool {
    match block {
        Block::Paragraph { text, marks, .. } | Block::Card { text, marks, .. } => sound(marks, text),
        Block::Heading { level, text, marks, .. } => matches!(level, 2 | 3) && sound(marks, text),
        Block::Quote {
            text, marks, source, ..
        } => {
            sound(marks, text)
                && source
                    .as_deref()
                    .is_none_or(|source| visible_length(source) <= MAX_SOURCE)
        }
        Block::List { start, items, .. } => {
            (1..=9999).contains(start)
                && items.len() <= MAX_ITEMS
                && items
                    .iter()
                    .all(|item| item.depth <= MAX_DEPTH && sound(&item.marks, &item.text))
        }
        Block::Code { language, .. } => CODE_LANGUAGES.contains(&language.as_str()),
        Block::Divider { .. } => true,
        Block::Columns {
            mobile_order, columns, ..
        } => {
            let mut order = mobile_order.clone();
            order.sort_unstable();
            (2..=3).contains(&columns.len())
                && order.len() == columns.len()
                && order.iter().enumerate().all(|(at, place)| usize::from(*place) == at)
                && columns
                    .iter()
                    .all(|column| column.blocks.iter().all(|inner| COLUMN_BLOCKS.contains(&inner.kind())))
        }
        Block::Poll { poll, .. } => poll_well_formed(poll),
        Block::Image { alt, caption, .. } => {
            visible_length(alt) <= MAX_ALT
                && caption
                    .as_deref()
                    .is_none_or(|caption| visible_length(caption) <= MAX_CAPTION)
        }
    }
}

fn named(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn poll_well_formed(poll: &Poll) -> bool {
    let mut keys = HashSet::new();

    visible_length(&poll.question) <= MAX_QUESTION
        && poll.hint.as_deref().is_none_or(|hint| visible_length(hint) <= MAX_HINT)
        && poll.options.len() <= MAX_OPTIONS
        && poll.options.iter().all(|option| {
            named(&option.key)
                && keys.insert(option.key.as_str())
                && visible_length(&option.label) <= MAX_OPTION
                && visible_length(&option.alt) <= MAX_ALT
        })
        && poll
            .max_choices
            .is_none_or(|max| (1..=MAX_OPTIONS as u32).contains(&max))
        && (poll.mode != PollMode::Scale
            || (0..=MAX_SCALE).contains(&poll.scale_min) && (0..=MAX_SCALE).contains(&poll.scale_max))
        && poll
            .closes_in_hours
            .is_none_or(|hours| (1..=MAX_POLL_HOURS).contains(&hours))
        && poll.quorum.is_none_or(|quorum| (1..=MAX_QUORUM).contains(&quorum))
}

/// What keeps a poll from going out, if anything.
fn unready(poll: &Poll) -> Option<PollFault> {
    if poll.question.is_empty() {
        return Some(PollFault::Question);
    }
    if poll.options.iter().any(|option| option.label.is_empty()) {
        return Some(PollFault::Label);
    }
    // One thing may be rated; a choice needs two.
    let fewest = if poll.mode == PollMode::Scale { 1 } else { 2 };
    let different: HashSet<String> = poll.options.iter().map(|option| normalized(&option.label)).collect();
    if different.len() < fewest {
        return Some(PollFault::Options);
    }
    if poll
        .max_choices
        .is_some_and(|max| max < 2 || max as usize > different.len())
    {
        return Some(PollFault::Most);
    }
    if poll.mode == PollMode::Scale && !(1..MAX_SCALE_STEPS).contains(&(poll.scale_max - poll.scale_min)) {
        return Some(PollFault::Scale);
    }

    (poll.hide_until_closed && poll.closes_in_hours.is_none()).then_some(PollFault::Hidden)
}

/// Before votes are taken, answers worded alike become the first of them.
pub fn merge_duplicates(blocks: &mut [Block]) {
    for block in blocks {
        if let Block::Poll { poll, .. } = block {
            let mut seen = HashSet::new();
            poll.options.retain(|option| seen.insert(normalized(&option.label)));
        }
    }
}

/// What a draft may hold: well formed and within the limits, but possibly empty.
pub fn check(blocks: &[Block], max_chars: usize, max_images: usize) -> Result<(), ContentError> {
    let all = walk(blocks);
    if all.len() > MAX_BLOCKS {
        return Err(ContentError::TooManyBlocks);
    }
    let mut keys = HashSet::new();
    for block in all {
        let key = block.key();
        if !named(key) || !keys.insert(key) || !well_formed(block) {
            return Err(ContentError::Invalid);
        }
    }
    let media = media_of(blocks);
    if media.len() > max_images {
        return Err(ContentError::TooManyImages);
    }
    if media.iter().collect::<HashSet<_>>().len() != media.len() {
        return Err(ContentError::Invalid);
    }
    let length = length(blocks);
    if length > max_chars {
        return Err(ContentError::TooLong(length));
    }

    Ok(())
}

/// What may be published: a checked draft with something in it. One picture is enough; a
/// divider alone is not.
pub fn check_publishable(blocks: &[Block], max_chars: usize, max_images: usize) -> Result<(), ContentError> {
    if length(blocks) == 0 && media_of(blocks).is_empty() {
        return Err(ContentError::Empty);
    }
    check(blocks, max_chars, max_images)?;
    let fault = blocks.iter().find_map(|block| match block {
        Block::Poll { poll, .. } => unready(poll),
        _ => None,
    });

    fault.map_or(Ok(()), |fault| Err(ContentError::Poll(fault)))
}
