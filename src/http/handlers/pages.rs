use laravel::inertia::{self, Page, props};

#[laravel::auth::page(home)]
pub async fn home() -> Page {
    inertia::render("Home", props! {})
}

pub async fn profile() -> Page {
    inertia::render("Profile", props! {})
}

/// A part of the portal that is not built yet, shown as an honest empty state.
fn section(name: &'static str) -> Page {
    inertia::render("Section", props! { "section" => name })
}

pub async fn friends() -> Page {
    section("friends")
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
