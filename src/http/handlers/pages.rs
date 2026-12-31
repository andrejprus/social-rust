use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::domain::legal;
use crate::domain::navigation;

/// A part of the portal that is not built yet, shown as an honest empty state. A module that
/// is switched off does not exist.
pub async fn section(module: &'static str, name: &'static str) -> laravel::Result<Page> {
    if !navigation::enabled(module) {
        laravel::abort!(404);
    }

    Ok(inertia::render("Section", props! { "section" => name }))
}

/// Every module the account may open; the list comes with the navigation of every page.
pub async fn sections() -> Page {
    inertia::render("Sections", props! {})
}

/// What the header's search asks for.
#[laravel::query]
pub struct SearchQuery {
    q: Option<String>,
}

/// Longer than anybody types, short enough to echo back.
const SEARCH_MAX: usize = 100;

pub async fn search(Query(query): Query<SearchQuery>) -> Page {
    let words: String = query.q.unwrap_or_default().trim().chars().take(SEARCH_MAX).collect();

    inertia::render("Search", props! { "query" => words })
}

/// Every icon of the interface with its key, for whoever designs a screen. Never in production.
pub async fn icon_catalog() -> laravel::Result<Page> {
    if laravel::config().app.env.is_production() {
        laravel::abort!(404);
    }

    Ok(inertia::render("IconCatalog", props! {}))
}

/// The documents without a registry of revisions, to be written before the public launch.
fn document(name: &'static str) -> Page {
    inertia::render("Document", props! { "document" => name })
}

#[laravel::query]
pub struct RevisionQuery {
    /// An earlier revision; the one in force when left out.
    revision: Option<String>,
    locale: Option<String>,
}

/// A published text exactly as it was published.
async fn published(name: &'static str, asked: RevisionQuery) -> laravel::Result<Page> {
    let revision = match asked.revision {
        Some(revision) => Some(revision),
        None => legal::current(name).await?,
    };
    let locale = asked.locale.unwrap_or_else(laravel::lang::locale);
    let text = match revision {
        Some(revision) => legal::text(name, &revision, &locale).await?,
        None => None,
    };
    let Some(text) = text else {
        laravel::abort!(404);
    };

    Ok(inertia::render(
        "Document",
        props! {
            "document" => name,
            "version" => text.revision,
            "body" => text.body,
            "bodyLocale" => text.locale,
            "effectiveFrom" => text.effective_from,
        },
    ))
}

pub async fn terms(Query(asked): Query<RevisionQuery>) -> laravel::Result<Page> {
    published(legal::TERMS, asked).await
}

pub async fn privacy(Query(asked): Query<RevisionQuery>) -> laravel::Result<Page> {
    published(legal::PRIVACY, asked).await
}

pub async fn about() -> Page {
    document("about")
}

pub async fn help() -> Page {
    document("help")
}

pub async fn contact() -> Page {
    document("contact")
}

pub async fn report() -> Page {
    document("report")
}

pub async fn community_rules() -> Page {
    document("community_rules")
}

pub async fn cookies() -> Page {
    document("cookies")
}
