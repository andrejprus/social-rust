//! What a post is made of: typed blocks, never markup. The server rebuilds them from what was
//! sent, so only what is listed here can ever be stored.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

use crate::models::PostFormat;

/// More blocks than this in one post are refused.
pub const MAX_BLOCKS: usize = 200;
pub const MAX_ALT: usize = 300;
pub const MAX_CAPTION: usize = 300;
const MAX_KEY: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Paragraph {
        key: String,
        text: String,
    },
    /// A picture of the post's author, named by its media asset.
    Image {
        key: String,
        media: u64,
        alt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
}

impl Block {
    pub fn key(&self) -> &str {
        match self {
            Self::Paragraph { key, .. } | Self::Image { key, .. } => key,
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
    /// An unknown block, a repeated or malformed key, or an overlong description.
    Invalid,
}

/// The characters a reader sees: one for a letter with its accents or one emoji.
pub fn visible_length(text: &str) -> usize {
    text.graphemes(true).count()
}

/// Line endings made the same and blank lines at both ends removed. Spaces that do not break
/// are kept.
fn trimmed(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = text.split('\n').collect();
    let blank = |line: &&str| line.chars().all(|c| c.is_whitespace() && c != '\u{a0}');
    while lines.first().is_some_and(blank) {
        lines.remove(0);
    }
    while lines.last().is_some_and(blank) {
        lines.pop();
    }

    lines.join("\n")
}

/// The blocks as they are stored: empty paragraphs dropped, text trimmed of blank lines.
pub fn normalize(blocks: Vec<Block>) -> Vec<Block> {
    blocks
        .into_iter()
        .filter_map(|block| match block {
            Block::Paragraph { key, text } => {
                let text = trimmed(&text);
                (!text.is_empty()).then_some(Block::Paragraph { key, text })
            }
            Block::Image {
                key,
                media,
                alt,
                caption,
            } => Some(Block::Image {
                key,
                media,
                alt: alt.trim().to_owned(),
                caption: caption
                    .map(|caption| caption.trim().to_owned())
                    .filter(|caption| !caption.is_empty()),
            }),
        })
        .collect()
}

/// The words of the post alone, for search, previews and counting.
pub fn plain_text(blocks: &[Block]) -> String {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Paragraph { text, .. } => Some(text.as_str()),
            Block::Image { .. } => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub fn length(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph { text, .. } => visible_length(text),
            Block::Image { .. } => 0,
        })
        .sum()
}

pub fn media_of(blocks: &[Block]) -> Vec<u64> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Image { media, .. } => Some(*media),
            Block::Paragraph { .. } => None,
        })
        .collect()
}

pub fn format(blocks: &[Block]) -> PostFormat {
    let images = blocks.iter().any(|block| matches!(block, Block::Image { .. }));
    let words = blocks.iter().any(|block| matches!(block, Block::Paragraph { .. }));

    match (words, images) {
        (true, true) => PostFormat::Mixed,
        (false, true) => PostFormat::Image,
        _ => PostFormat::Text,
    }
}

/// What a draft may hold: well formed and within the limits, but possibly empty.
pub fn check(blocks: &[Block], max_chars: usize, max_images: usize) -> Result<(), ContentError> {
    if blocks.len() > MAX_BLOCKS {
        return Err(ContentError::TooManyBlocks);
    }
    let mut keys = HashSet::new();
    for block in blocks {
        let key = block.key();
        let well_formed = !key.is_empty()
            && key.len() <= MAX_KEY
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !well_formed || !keys.insert(key) {
            return Err(ContentError::Invalid);
        }
        if let Block::Image { alt, caption, .. } = block
            && (visible_length(alt) > MAX_ALT
                || caption
                    .as_deref()
                    .is_some_and(|caption| visible_length(caption) > MAX_CAPTION))
        {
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

/// What may be published: a checked draft with something in it. One picture is enough.
pub fn check_publishable(blocks: &[Block], max_chars: usize, max_images: usize) -> Result<(), ContentError> {
    if blocks.is_empty() {
        return Err(ContentError::Empty);
    }

    check(blocks, max_chars, max_images)
}
