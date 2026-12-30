//! How one reader's feed is laid out and what its cards say and offer. Only the reader's own
//! screen changes: nothing here decides what they may read.

use laravel::db;
use laravel::model::update;
use serde::{Deserialize, Serialize};

use super::prefs;
use crate::domain::shared::{self, Source};

pub const LAYOUTS: [&str; 4] = ["cards", "columns", "grid", "list"];
pub const TEXT_WIDTHS: [&str; 2] = ["usual", "wide"];
/// Characters of a long post shown before the rest is asked for; nought shows it all.
pub const TEASERS: [i64; 4] = [0, 280, 600, 1200];
pub const DATES: [&str; 2] = ["relative", "full"];
pub const AVATARS: [&str; 2] = ["photo", "initials"];
pub const ACTIONS: [&str; 2] = ["top", "bottom"];
pub const SWIPES: [&str; 3] = ["off", "left", "right"];
pub const READER_WIDTHS: [&str; 3] = ["narrow", "usual", "wide"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Display {
    pub layout: String,
    pub text_width: String,
    pub teaser: i64,
    pub reading_time: bool,
    pub dates: String,
    /// Names the language each post is written in.
    pub language: bool,
    pub avatars: String,
    /// Says which of the reader's sources brought each post.
    pub source_path: bool,
    /// Where the actions of a card stand: `bottom` is under the thumb.
    pub actions: String,
    pub rare_in_menu: bool,
    pub hints: bool,
    pub swipe: String,
    /// Dims the cards around the one being read.
    pub focus: bool,
    pub reader_width: String,
    pub night_rollup: bool,
    pub day_rollup: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            layout: "cards".to_owned(),
            text_width: "usual".to_owned(),
            teaser: 600,
            reading_time: true,
            dates: "relative".to_owned(),
            language: false,
            avatars: "photo".to_owned(),
            source_path: false,
            actions: "top".to_owned(),
            rare_in_menu: true,
            hints: true,
            swipe: "off".to_owned(),
            focus: false,
            reader_width: "usual".to_owned(),
            night_rollup: true,
            day_rollup: true,
        }
    }
}

impl Display {
    /// Whether every value is one that is offered.
    pub fn offered(&self) -> bool {
        LAYOUTS.contains(&self.layout.as_str())
            && TEXT_WIDTHS.contains(&self.text_width.as_str())
            && TEASERS.contains(&self.teaser)
            && DATES.contains(&self.dates.as_str())
            && AVATARS.contains(&self.avatars.as_str())
            && ACTIONS.contains(&self.actions.as_str())
            && SWIPES.contains(&self.swipe.as_str())
            && READER_WIDTHS.contains(&self.reader_width.as_str())
    }
}

pub async fn of(user: u64) -> laravel::Result<Display> {
    Ok(prefs::find(user)
        .await?
        .and_then(|row| serde_json::from_str(&row.view).ok())
        .unwrap_or_default())
}

/// [`of`] for pages that only show it.
pub async fn cached(user: u64) -> laravel::Result<Display> {
    let sources = [Source::Own(user)];

    shared::remember(user, "feed-display", &sources, shared::CHOICES_MINUTES, || of(user)).await
}

/// Stores the layout; `false` where a value is not offered.
pub async fn save(user: u64, chosen: Display) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(user), async {
        if !chosen.offered() {
            return Ok(false);
        }
        db::transaction(async |_| {
            let mut row = prefs::row(user).await?;
            let view = serde_json::to_string(&chosen)?;
            update!(row { view: view }).await?;

            Ok(true)
        })
        .await
    })
    .await
}

/// The reader view remembers the line width chosen in it.
pub async fn set_reader_width(user: u64, width: &str) -> laravel::Result<bool> {
    shared::then_changed(Source::Own(user), async {
        let mut chosen = of(user).await?;
        width.clone_into(&mut chosen.reader_width);

        save(user, chosen).await
    })
    .await
}
