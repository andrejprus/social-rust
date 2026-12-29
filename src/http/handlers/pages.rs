use laravel::inertia::{self, Page, props};

use crate::domain::registration::TERMS_VERSION;

#[laravel::auth::page(home)]
pub async fn feed() -> Page {
    inertia::render("Home", props! {})
}

/// A part of the portal that is not built yet, shown as an honest empty state.
fn section(name: &'static str) -> Page {
    inertia::render("Section", props! { "section" => name })
}

pub async fn people() -> Page {
    section("people")
}

pub async fn messages() -> Page {
    section("messages")
}

pub async fn groups() -> Page {
    section("groups")
}

pub async fn videos() -> Page {
    section("videos")
}

pub async fn marketplace() -> Page {
    section("marketplace")
}

pub async fn notifications() -> Page {
    section("notifications")
}

pub async fn saved() -> Page {
    section("saved")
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
