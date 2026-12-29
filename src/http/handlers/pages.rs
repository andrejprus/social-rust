use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::session::Session;

use crate::domain::navigation;
use crate::domain::registration::TERMS_VERSION;
use crate::models::User;

#[laravel::auth::page(home)]
pub async fn feed(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    Ok(inertia::render(
        "Home",
        props! { "published" => super::posts::published_notice(user.id, &session).await? },
    ))
}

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

/// Short placeholder documents, to be replaced before the public launch.
fn document(name: &'static str) -> Page {
    inertia::render("Document", props! { "document" => name, "version" => TERMS_VERSION })
}

pub async fn terms() -> Page {
    document("terms")
}

pub async fn privacy() -> Page {
    document("privacy")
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
