//! Addresses without a screen of their own yet: modules to come and addresses that moved.

use laravel::inertia::Page;
use laravel::prelude::*;

use super::pages::section;

macro_rules! coming {
    ($($handler:ident => $module:literal, $name:literal;)*) => {$(
        pub async fn $handler() -> laravel::Result<Page> {
            section($module, $name).await
        }
    )*};
}

coming! {
    people => "people", "people";
    messages => "messages", "messages";
    groups => "groups", "groups";
    videos => "videos", "videos";
    marketplace => "marketplace", "marketplace";
    saved => "saved", "saved";
    events => "events", "events";
    pages => "pages", "pages";
    forum => "forum", "forum";
    wiki => "wiki", "wiki";
    places => "places", "places";
    trips => "trips", "trips";
    learning => "learning", "learning";
    jobs => "jobs", "jobs";
    services => "services", "services";
    shops => "shops", "shops";
    photos => "photos", "photos";
    stories => "stories", "stories";
    articles => "articles", "articles";
    polls => "polls", "polls";
    plans => "plans", "plans";
    games => "games", "games";
    memories => "memories", "memories";
    wishlists => "wishlists", "wishlists";
    goals => "goals", "goals";
    reminders => "reminders", "reminders";
    journal => "journal", "journal";
    dating => "dating", "dating";
    create_story => "stories", "create_story";
    create_photo => "photos", "create_photo";
    create_group => "groups", "create_group";
    create_event => "events", "create_event";
    create_listing => "marketplace", "create_listing";
}

pub async fn create_post() -> Redirect {
    Redirect::to("/posts/create")
}

pub async fn former_home() -> Redirect {
    Redirect::to("/feed")
}

pub async fn former_settings() -> Redirect {
    Redirect::to("/settings/profile")
}
