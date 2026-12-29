//! The feed as its reader opens and pages it. Everything shown is found again on every
//! request with the reader's rights of that moment.

use laravel::cookie::Cookie;
use laravel::inertia::{self, ProvidesScrollMetadata, ScrollMetadata, props};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::{Value, json};

use crate::domain::feed::scope::Scope;
use crate::domain::feed::window::{self, Arrangement, Cursor, Empty, Filters, Item};
use crate::domain::feed::{Tab, prefs};
use crate::domain::friends;
use crate::domain::posts::LANGUAGES;
use crate::models::User;

/// Remembers the feed last chosen on this device, where the reader asked for that.
const DEVICE_TAB: &str = "feed_tab";

/// What of the feed to show, taken from the address as it is.
#[laravel::query]
pub struct Reading {
    tab: Option<String>,
    cursor: Option<String>,
    source: Option<String>,
    format: Option<String>,
    period: Option<String>,
    read: Option<String>,
    language: Option<String>,
    zone: Option<String>,
    /// A post a link from elsewhere points at.
    post: Option<String>,
    /// Asks for the newest, from the top.
    fresh: Option<String>,
}

impl Reading {
    fn filters(&self) -> Filters {
        let value = |value: &Option<String>| value.clone().unwrap_or_default();

        Filters {
            source: value(&self.source),
            format: value(&self.format),
            period: value(&self.period),
            read: value(&self.read),
            language: value(&self.language),
            zone: value(&self.zone),
        }
    }
}

/// One page as the infinite scroll reads it.
#[derive(Serialize)]
struct Posts {
    data: Vec<Item>,
    /// Said only where the first page holds nothing.
    empty: Option<Empty>,
    #[serde(skip)]
    current: Option<String>,
    #[serde(skip)]
    next: Option<String>,
}

impl ProvidesScrollMetadata for Posts {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors("cursor", None, self.next.clone(), self.current.clone())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TabLink {
    key: Tab,
    /// Something unseen came out there since the last visit.
    has_new: bool,
}

/// The tabs that have something to draw from; the open one and the common one always show.
async fn tabs(scope: &Scope, open: Tab, previous: Option<laravel::time::Timestamp>) -> laravel::Result<Vec<TabLink>> {
    let mut links = Vec::new();
    for tab in Tab::EVERY {
        if tab != open && tab != Tab::All && !scope.has_sources(tab).await? {
            continue;
        }
        let has_new = match previous {
            Some(visit) if tab != open => window::has_new(scope, tab, visit).await?,
            _ => false,
        };
        links.push(TabLink { key: tab, has_new });
    }

    Ok(links)
}

/// The sources a reader can narrow a feed to.
async fn source_choices(scope: &Scope) -> laravel::Result<Vec<Value>> {
    let authors = scope.followed();
    let mut people = friends::summaries(scope.viewer, &authors).await?;
    people.sort_by_key(|person| person.name.to_lowercase());
    let mut choices: Vec<Value> = people
        .into_iter()
        .take(100)
        .map(|person| json!({ "value": format!("author:{}", person.id), "name": person.name }))
        .collect();
    choices.extend(
        scope
            .topics
            .iter()
            .map(|topic| json!({ "value": format!("topic:{topic}"), "topic": topic })),
    );

    Ok(choices)
}

#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(reading): Query<Reading>,
    request: Request,
) -> laravel::Result<Response> {
    let settings = prefs::settings(user.id).await?;
    let asked = reading.tab.as_deref().and_then(Tab::parse);
    let device = settings
        .remember_tab
        .then(|| request.cookie(DEVICE_TAB))
        .flatten()
        .and_then(|tab| Tab::parse(&tab));
    let tab = asked
        .or(device)
        .or_else(|| Tab::parse(&settings.tab))
        .unwrap_or_default();
    let filters = reading.filters();
    let fresh = reading.fresh.is_some();
    let paging = reading.cursor.as_deref().and_then(Cursor::decode);
    // Paging on is part of the same visit.
    let visit = match paging {
        Some(cursor) => prefs::Visit {
            previous: prefs::find(user.id).await?.and_then(|row| row.previous_visit_at),
            first: false,
            slice: cursor.slice,
            last_post: None,
        },
        None => prefs::visit(user.id, fresh).await?,
    };
    let mut cursor = paging.unwrap_or_else(|| Cursor::start(visit.slice));
    let mut resumed = false;
    let resume =
        paging.is_none() && settings.open_at == "resume" && !fresh && !filters.active() && reading.post.is_none();
    if resume
        && let Some(id) = visit.last_post
        && let Some(post) = crate::models::Post::find(id).await?
        && window::linked(user.id, &post.public_id).await?.is_some()
    {
        cursor = Cursor::from(visit.slice, &post);
        resumed = true;
    }
    let linked = match &reading.post {
        Some(id) if paging.is_none() => Some(window::linked(user.id, id).await?),
        _ => None,
    };
    let scope = Scope::of(user.id).await?;
    // Whoever has nothing to read yet is offered somewhere to start.
    let starting = !scope.has_sources(Tab::All).await?;
    let arrangement = Arrangement {
        faves_first: settings.order_by == "faves",
        fave_share: settings.fave_share,
        previous_visit: visit.previous,
    };
    let viewer = user.id;
    let narrowing = filters.clone();
    let first_page = paging.is_none();
    let current = paging.map(|cursor| cursor.encode());

    let page = inertia::render(
        "Feed/Index",
        props! {
            posts => inertia::scroll_with(async move || -> laravel::Result<Posts> {
                let scope = Scope::of(viewer).await?;
                let found = window::page(&scope, tab, &narrowing, cursor, arrangement).await?;
                let empty = match found.items.is_empty() && first_page {
                    true => Some(window::why_empty(&scope, tab, &narrowing).await?),
                    false => None,
                };

                Ok(Posts {
                    data: found.items,
                    empty,
                    current,
                    next: found.next.map(|next| next.encode()),
                })
            })
            .match_on("data.id")
            .rescue(),
            "tab" => tab,
            "tabs" => tabs(&scope, tab, visit.previous).await?,
            "filters" => filters,
            "sources" => source_choices(&scope).await?,
            "languages" => LANGUAGES,
            "order" => settings.order_by,
            "welcome" => json!({ "first": visit.first, "starting": starting }),
            "resumed" => resumed,
            "linked" => linked.map(|post| json!({ "post": post })),
            "published" => super::posts::published_notice(user.id, &session).await?,
            if starting {
                suggestions => inertia::defer(async move || window::suggestions(viewer).await)
                    .group("start")
                    .rescue(),
                sample => inertia::defer(async move || window::sample(viewer).await)
                    .group("start")
                    .rescue(),
            }
        },
    );
    let mut response = page.into_response();
    if settings.remember_tab
        && let Some(tab) = asked
    {
        response = response.with_cookie(Cookie::new(DEVICE_TAB, tab.as_str()).forever());
    }

    Ok(response)
}

/// How many posts a choice of filters would leave.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(reading): Query<Reading>,
) -> laravel::Result<Json<Value>> {
    let tab = reading.tab.as_deref().and_then(Tab::parse).unwrap_or_default();
    let count = window::count(&Scope::of(user.id).await?, tab, &reading.filters()).await?;

    Ok(Json(json!({ "count": count })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Seen {
    #[serde(default)]
    posts: Vec<String>,
    /// The card at the top of the screen.
    position: Option<String>,
}

/// Notes what was on the reader's screen.
pub async fn seen(Authenticated(user): Authenticated<User>, Valid(form): Valid<Seen>) -> laravel::Result<Json<Value>> {
    if form.posts.len() > prefs::MAX_SEEN {
        let mut errors = InvalidInput::new();
        errors.add("posts", laravel::lang::get!("feed.too_many"));
        return Err(errors.into());
    }
    prefs::seen(user.id, &form.posts, form.position.as_deref()).await?;

    Ok(Json(json!({ "ok": true })))
}
