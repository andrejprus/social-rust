//! One stretch of a list that grows as the reader asks for more.

use laravel::inertia::{ProvidesScrollMetadata, ScrollMetadata};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Scrolled<T> {
    pub data: Vec<T>,
    /// Where this stretch and the next one begin, as the address names them.
    #[serde(skip)]
    pub current: Option<String>,
    #[serde(skip)]
    pub next: Option<String>,
}

impl<T> ProvidesScrollMetadata for Scrolled<T> {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors("cursor", None, self.next.clone(), self.current.clone())
    }
}
