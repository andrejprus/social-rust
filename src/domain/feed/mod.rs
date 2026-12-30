//! The feed: what reaches a reader from the sources they chose. The right to read, blocks and
//! the reader's own mutes are part of the query, so nothing hidden is counted, ordered or
//! paged, and every page is checked again as it is read.

pub mod audit;
pub mod covers;
pub mod display;
pub mod manage;
pub mod merge;
pub mod position;
pub mod prefs;
pub mod rank;
pub mod ranked;
pub mod reads;
pub mod rules;
pub mod scope;
pub mod sets;
pub mod source;
pub mod sync;
pub mod window;

use serde::Serialize;

/// The mute value that stands for every feed.
pub const EVERY_TAB: &str = "every";

/// One of the feeds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    /// Everything, in one chronology: own posts, friends, followed authors and topics.
    #[default]
    All,
    /// Subscriptions alone.
    Following,
    /// The friends the reader pinned as close.
    Close,
    /// Favourite authors.
    Faves,
    /// One of the reader's own sets. It is not among [`Tab::EVERY`]: which set is said
    /// beside it, and nothing kept per feed is kept for it.
    Set,
}

impl Tab {
    pub const EVERY: [Self; 4] = [Self::All, Self::Following, Self::Close, Self::Faves];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Following => "following",
            Self::Close => "close",
            Self::Faves => "faves",
            Self::Set => "set",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|tab| tab.as_str() == value)
    }
}
