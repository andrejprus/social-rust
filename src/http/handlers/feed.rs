//! The feed as its reader opens and pages it. Everything shown is found again on every
//! request with the reader's rights of that moment.

use std::sync::Arc;

use laravel::cookie::Cookie;
use laravel::http::Redirect;
use laravel::inertia::{self, ProvidesScrollMetadata, ScrollMetadata, props};
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::{Value, json};

use crate::domain::feed::scope::Scope;
use crate::domain::feed::window::{self, Arrangement, Cursor, Empty, Filters, Item};
use crate::domain::feed::{Tab, display, prefs, rank, ranked, reads, rules, sets, sync};
use crate::domain::friends;
use crate::domain::posts::LANGUAGES;
use crate::domain::shared::{self, Source};
use crate::models::User;

/// Remembers the feed last chosen on this device, where the reader asked for that.
const DEVICE_TAB: &str = "feed_tab";

/// The kept list whose positions the reader pinned for this visit.
const PINNED: &str = "feed_pinned";

/// Set while the reader looks at everything, their own rules aside, for this visit.
pub const RULES_OFF: &str = "feed_rules_off";

fn rules_apply(session: &Session) -> bool {
    !session.get::<bool>(RULES_OFF).unwrap_or(false)
}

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
    /// One of the reader's own sets.
    set: Option<String>,
    /// A post a link from elsewhere points at.
    post: Option<String>,
    /// Opens the feed on a day, `YYYY-MM-DD`.
    date: Option<String>,
    /// Opens the feed at a post, to come back to it after a jump.
    at: Option<String>,
    /// Asks for the newest, from the top.
    fresh: Option<String>,
    /// The kept list an explanation is asked about.
    window: Option<String>,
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
            set: value(&self.set),
        }
    }
}

/// The set asked for; another's number, like text that is none, is not found.
async fn chosen(user: u64, value: &str) -> laravel::Result<Option<sets::Resolved>> {
    if value.is_empty() {
        return Ok(None);
    }
    let found = match value.parse() {
        Ok(id) => sets::Library::of(user).await?.resolve(id),
        Err(_) => None,
    };
    let Some(found) = found else {
        laravel::abort!(404);
    };

    Ok(Some(found))
}

/// The feed asked for: a set, or the tab named.
fn asked_tab(tab: Option<&str>, set: Option<&sets::Resolved>) -> Tab {
    match set {
        Some(_) => Tab::Set,
        None => tab.and_then(Tab::parse).unwrap_or_default(),
    }
}

/// What the feed page says of the reader's sets: the tabs, their keys and the open one.
async fn sets_told(user: u64, library: &sets::Library, open: Option<&sets::Resolved>) -> laravel::Result<Value> {
    let today = rules::today(user).await?;
    let tabs: Vec<Value> = library
        .sets
        .iter()
        .filter(|set| !sets::out_of_season(set, today))
        .map(|set| {
            json!({
                "id": set.id,
                "name": set.name,
                "cover": set.cover,
                "hotkey": set.hotkey,
                "onHome": set.on_home,
            })
        })
        .collect();
    let mut current = None;
    if let Some(set) = open.and_then(|open| library.set(open.id)) {
        current = Some(json!({
            "id": set.id,
            "name": set.name,
            "description": set.description,
            "cover": set.cover,
            "updates": sets::update_waits(user, set).await?,
        }));
    }

    Ok(json!({ "tabs": tabs, "open": current }))
}

/// One page as the infinite scroll reads it.
#[derive(Serialize)]
struct Posts {
    data: Vec<Item>,
    /// Said only where the first page holds nothing.
    empty: Option<Empty>,
    /// What of the slice is below and above this page, and how far back it goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    remaining: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    above: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    oldest: Option<laravel::time::Timestamp>,
    #[serde(skip)]
    current: Option<String>,
    #[serde(skip)]
    previous: Option<String>,
    #[serde(skip)]
    next: Option<String>,
}

impl ProvidesScrollMetadata for Posts {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors("cursor", self.previous.clone(), self.next.clone(), self.current.clone())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TabLink {
    key: Tab,
    /// Something unseen came out there since the last visit.
    has_new: bool,
}

/// How the reader's order arranges a list.
async fn setup(user: u64, settings: &prefs::Settings) -> laravel::Result<rank::Setup> {
    Ok(rank::Setup {
        ranking: prefs::cached_priorities(user).await?.saved,
        replies: rank::Replies::of(&settings.order_by),
        faves_first: settings.order_by == "faves",
        share: settings.fave_share,
    })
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
    let viewer = scope.viewer;
    let sources = [Source::Own(viewer), Source::Graph];

    shared::remember(viewer, "source-choices", &sources, shared::NUMBERS_MINUTES, || {
        named_sources(scope)
    })
    .await
}

async fn named_sources(scope: &Scope) -> laravel::Result<Vec<Value>> {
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

/// What the page says of the reader's rules: how much they keep out here, and whether they
/// are set aside.
async fn rules_told(scope: &Scope, tab: Tab, filters: &Filters, applied: bool) -> laravel::Result<Value> {
    let (skipped, first) = window::skipped(scope, tab, filters).await?;
    let off = !applied
        && !crate::domain::feed::rules::cached_active(scope.viewer)
            .await?
            .is_empty();

    Ok(json!({ "skipped": skipped, "first": first, "off": off }))
}

#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(reading): Query<Reading>,
    request: Request,
) -> laravel::Result<Response> {
    let settings = prefs::cached_settings(user.id).await?;
    let asked = reading.tab.as_deref().and_then(Tab::parse);
    let device = settings
        .remember_tab
        .then(|| request.cookie(DEVICE_TAB))
        .flatten()
        .and_then(|tab| Tab::parse(&tab));
    let filters = reading.filters();
    // After publishing the reader has to find the post here, whatever slice was kept.
    let published = super::posts::published_notice(user.id, &session).await?;
    let fresh = reading.fresh.is_some() || published.is_some();
    let library = sets::Library::of(user.id).await?;
    // Asked for nothing in particular, the home screen opens on the set chosen for that.
    let bare = published.is_none()
        && [
            &reading.tab,
            &reading.set,
            &reading.cursor,
            &reading.date,
            &reading.at,
            &reading.post,
            &reading.fresh,
        ]
        .iter()
        .all(|value| value.is_none());
    if bare {
        let today = rules::today(user.id).await?;
        let start = library
            .sets
            .iter()
            .find(|set| set.starts_home && !sets::out_of_season(set, today));
        // The address names the set, so that the pages loaded after this one are its own.
        if let Some(set) = start {
            let kept = request
                .uri()
                .query()
                .map(|query| format!("{query}&"))
                .unwrap_or_default();

            return Ok(Redirect::to(format!("/feed?{kept}set={}", set.id)).into_response());
        }
    }
    let set = chosen(user.id, &filters.set).await?;
    let tab = match set {
        Some(_) => Tab::Set,
        None => asked
            .or(device)
            .or_else(|| Tab::parse(&settings.tab))
            .unwrap_or_default(),
    };
    // Every order but the newest is worked out once and kept; a set is read by time.
    let ordered = settings.order_by != "newest" && tab != Tab::Set;
    let setup = setup(user.id, &settings).await?;
    let asked_place = reading.cursor.as_deref().filter(|_| ordered).and_then(ranked::decode);
    // A list that is gone is read again from the top.
    let (mut kept, place) = match asked_place {
        Some((ref token, from, to)) => match ranked::find(user.id, token).await? {
            Some(window) => (Some(window), Some((from, to))),
            None => (None, None),
        },
        None => (None, None),
    };
    let paging = match &kept {
        Some(window) => Some(Cursor::start(window.slice_at)),
        None => reading.cursor.as_deref().filter(|_| !ordered).and_then(Cursor::decode),
    };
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
    let rules = rules_apply(&session);
    let mut scope = Scope::reading(user.id, rules, set.clone()).await?;
    scope.read_at(cursor.slice).await?;
    // What is new in a set is counted from when it was last opened.
    if let Some(set) = &set
        && paging.is_none()
    {
        sets::opened(user.id, set.id).await?;
    }
    let told = sets_told(user.id, &library, set.as_ref()).await?;
    let zone = prefs::find(user.id).await?.map(|row| row.zone);
    let zone = Some(filters.zone.clone())
        .filter(|zone| prefs::known_zone(zone))
        .or(zone)
        .unwrap_or_else(|| "UTC".to_owned());
    // A day is asked for once; the pages after it carry a cursor.
    let mut day = None;
    if paging.is_none()
        && let Some(asked) = reading.date.as_deref()
    {
        let Some(end) = crate::domain::day_start(asked, 1, &zone) else {
            let mut errors = InvalidInput::new();
            errors.add("date", laravel::lang::get!("feed.bad_date"));
            return Err(errors.into());
        };
        let shown = window::nearest_day(&scope, tab, &filters, asked, &zone).await?;
        let end = shown
            .as_deref()
            .and_then(|shown| crate::domain::day_start(shown, 1, &zone))
            .unwrap_or(end);
        cursor = Cursor::before(visit.slice, end);
        day = Some(json!({ "asked": asked, "shown": shown }));
    }
    if paging.is_none()
        && let Some(id) = reading.at.as_deref()
        && let Some(post) = crate::domain::posts::find(id).await?
        && window::linked(user.id, id).await?.is_some()
    {
        cursor = Cursor::from(visit.slice, &post);
    }
    let resume = paging.is_none()
        && day.is_none()
        && reading.at.is_none()
        && settings.open_at == "resume"
        && !fresh
        && !filters.active()
        && tab != Tab::Set
        && reading.post.is_none();
    if resume
        && !ordered
        && let Some(id) = visit.last_post
        && let Some(post) = crate::models::Post::find(id).await?
        && window::linked(user.id, &post.public_id).await?.is_some()
    {
        cursor = Cursor::from(visit.slice, &post);
        resumed = true;
    }
    let mut from = 0;
    let mut pinned = None;
    if fresh {
        session.forget(PINNED);
    }
    if ordered {
        pinned = session.get::<String>(PINNED);
        // A list made under other rules, mutes or sources holds back what is wanted now.
        if kept
            .as_ref()
            .is_some_and(|window| !ranked::current(window, &scope.stamp()))
        {
            kept = None;
        }
        if kept.is_none() {
            let key = ranked::list_key(tab, &filters, &setup, cursor.after, &scope.stamp());
            // The pinned list, or the one the reading stopped in, while it still exists.
            if !fresh
                && let Some(token) = pinned.as_deref()
                && let Some(window) = ranked::find(user.id, token).await?
                && window.list_key == key
            {
                kept = Some(window);
            }
            if resume && let Some(id) = visit.last_post {
                // A pinned list stays whether or not it holds the last post read.
                let held = match &kept {
                    Some(window) => Some(window.clone()),
                    None => ranked::latest(user.id, &key).await?,
                };
                if let Some(window) = held
                    && let Some(at) = ranked::place_of(&window, id)
                {
                    from = at;
                    resumed = at > 0;
                    kept = Some(window);
                }
            }
        }
    }
    let window_kept = match (ordered, kept) {
        (false, _) => None,
        (true, Some(window)) => Some(window),
        (true, None) => Some(ranked::open(&scope, tab, &filters, cursor.slice, cursor.after, setup).await?),
    };
    // A kept list is read at its own moment.
    if let Some(window) = &window_kept {
        cursor.slice = window.slice_at;
        scope.read_at(cursor.slice).await?;
    }
    let scope = Arc::new(scope);
    let place = place.unwrap_or((from, None));
    let token = window_kept.as_ref().map(|window| window.token.clone());
    let pinned = pinned.is_some() && pinned == token;
    let linked = match &reading.post {
        Some(id) if paging.is_none() => Some(window::linked(user.id, id).await?),
        _ => None,
    };
    // Whoever has nothing to read yet is offered somewhere to start.
    let starting = filters.set.is_empty() && !scope.has_sources(Tab::All).await?;
    let arrangement = Arrangement {
        previous_visit: visit.previous,
    };
    let viewer = user.id;
    let listed = Arc::clone(&scope);
    let narrowing = filters.clone();
    let first_page = paging.is_none();
    let current = match &token {
        Some(token) => asked_place.is_some().then(|| ranked::cursor(token, place.0, place.1)),
        None => paging.map(|cursor| cursor.encode()),
    };
    let ranged = !filters.active() && !ordered;
    let window_of = json!({
        // A page that starts elsewhere is another list; the pages after it are the same one.
        "key": format!(
            "{tab}.{set}.{slice}.{day}.{at}.{source}.{format}.{period}.{read}.{language}.{list}",
            set = filters.set,
            list = token.as_deref().unwrap_or_default(),
            source = filters.source,
            format = filters.format,
            period = filters.period,
            read = filters.read,
            language = filters.language,
            tab = tab.as_str(),
            slice = cursor.slice.as_microsecond(),
            day = reading.date.as_deref().unwrap_or_default(),
            at = reading.at.as_deref().unwrap_or_default(),
        ),
        "slice": cursor.slice.as_microsecond().to_string(),
        "seq": sync::latest().await?,
        "ranged": ranged,
        // The kept list, for explanations and for pinning its positions.
        "list": token,
        "pinned": pinned,
    });

    let page = inertia::render(
        "Feed/Index",
        props! {
            posts => inertia::scroll_with(async move || -> laravel::Result<Posts> {
                let scope = listed;
                let slice = window_kept.as_ref().map_or(cursor.slice, |window| window.slice_at);
                let (found, above) = match window_kept {
                    Some(window) => {
                        let found =
                            ranked::page(&scope, tab, &narrowing, window, place, setup, arrangement).await?;
                        // Paging down, what is above includes what the reader already holds.
                        let above = found.above.filter(|_| first_page || place.1.is_some());

                        (found, above)
                    }
                    None => {
                        let found = window::page(&scope, tab, &narrowing, cursor, arrangement).await?;
                        let above = found.above.filter(|_| first_page || cursor.newer);
                        let found = ranked::Page {
                            previous: found.previous.map(|previous| previous.encode()),
                            next: found.next.map(|next| next.encode()),
                            items: found.items,
                            remaining: found.remaining,
                            above: found.above,
                            oldest: found.oldest,
                        };

                        (found, above)
                    }
                };
                let empty = match found.items.is_empty() && first_page {
                    true => Some(window::why_empty(&scope, tab, &narrowing, slice).await?),
                    false => None,
                };

                Ok(Posts {
                    data: found.items,
                    empty,
                    remaining: found.remaining,
                    above,
                    oldest: found.oldest,
                    current,
                    previous: found.previous,
                    next: found.next,
                })
            })
            .match_on("data.id")
            .rescue(),
            "tab" => tab,
            "rules" => rules_told(&scope, tab, &filters, rules).await?,
            "tabs" => tabs(&scope, tab, visit.previous).await?,
            "filters" => filters,
            "sources" => source_choices(&scope).await?,
            "languages" => LANGUAGES,
            "order" => settings.order_by,
            "display" => display::cached(user.id).await?,
            "welcome" => json!({ "first": visit.first, "starting": starting }),
            "resumed" => resumed,
            "window" => window_of,
            "day" => day,
            "zone" => zone,
            "sessionLimit" => settings.session_limit,
            "keys" => settings.keys,
            "historyPrivate" => settings.history_private,
            "linked" => linked.map(|post| json!({ "post": post })),
            "published" => published,
            "sets" => told,
            setCounts => inertia::defer(async move || sets::new_counts(viewer, rules).await)
                .group("sets")
                .rescue(),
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

/// Why one post stands where it does in the reader's feed.
pub async fn explain(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(post): Params<String>,
    Query(reading): Query<Reading>,
) -> laravel::Result<Json<Value>> {
    let filters = reading.filters();
    let set = chosen(user.id, &filters.set).await?;
    let tab = asked_tab(reading.tab.as_deref(), set.as_ref());
    let settings = prefs::cached_settings(user.id).await?;
    let setup = setup(user.id, &settings).await?;
    let window = match reading.window.as_deref() {
        Some(token) => ranked::find(user.id, token).await?,
        None => None,
    };
    let order = match tab {
        Tab::Set => "newest",
        _ => &settings.order_by,
    };
    let scope = Scope::reading(user.id, rules_apply(&session), set).await?;
    let found = ranked::explain(&scope, tab, &filters, &post, order, setup, window.as_ref()).await?;
    let Some(found) = found else {
        laravel::abort!(404);
    };

    Ok(Json(json!(found)))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Pin {
    window: String,
}

/// Keeps the positions of the list being read for the rest of the visit.
pub async fn pin(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Pin>,
) -> laravel::Result<Redirect> {
    if ranked::find(user.id, &form.window).await?.is_none() {
        laravel::abort!(404);
    }
    session.put(PINNED, form.window);

    Ok(Redirect::back().with("status", laravel::lang::get!("flash.feed_pinned")))
}

pub async fn unpin(Authenticated(_): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    session.forget(PINNED);

    Ok(Redirect::back().with("status", laravel::lang::get!("flash.feed_unpinned")))
}

/// How many posts a choice of filters would leave.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(reading): Query<Reading>,
) -> laravel::Result<Json<Value>> {
    let filters = reading.filters();
    let set = chosen(user.id, &filters.set).await?;
    let tab = asked_tab(reading.tab.as_deref(), set.as_ref());
    let scope = Scope::reading(user.id, rules_apply(&session), set).await?;
    let count = window::count(&scope, tab, &filters).await?;

    Ok(Json(json!({ "count": count })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Seen {
    #[serde(default)]
    posts: Vec<String>,
    #[serde(default)]
    read: Vec<String>,
    /// The card at the top of the screen.
    position: Option<String>,
    /// The first and last of a stretch read through.
    #[serde(default)]
    range: Vec<String>,
    tab: Option<String>,
    zone: Option<String>,
}

/// Notes what was on the reader's screen.
pub async fn seen(Authenticated(user): Authenticated<User>, Valid(form): Valid<Seen>) -> laravel::Result<Json<Value>> {
    if form.posts.len() > prefs::MAX_SEEN || form.read.len() > prefs::MAX_SEEN {
        let mut errors = InvalidInput::new();
        errors.add("posts", laravel::lang::get!("feed.too_many"));
        return Err(errors.into());
    }
    let range = match form.range.as_slice() {
        [first, last] => Some((first.clone(), last.clone())),
        _ => None,
    };
    // A place in a set is no place to come back to in the feed.
    let position = form.position.filter(|_| form.tab.as_deref() != Some(Tab::Set.as_str()));
    reads::report(
        user.id,
        reads::Report {
            seen: form.posts,
            read: form.read,
            position,
            range,
            tab: form.tab.as_deref().and_then(Tab::parse),
            zone: form.zone,
        },
    )
    .await?;

    Ok(Json(json!({ "ok": true })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Watching {
    tab: Option<String>,
    source: Option<String>,
    format: Option<String>,
    period: Option<String>,
    read: Option<String>,
    language: Option<String>,
    zone: Option<String>,
    set: Option<String>,
    /// The number of the last change the page knows of.
    #[serde(default)]
    after: u64,
    /// The moment its slice was taken, in microseconds.
    since: String,
    #[serde(default)]
    shown: Vec<String>,
    #[serde(default)]
    reveal: bool,
}

/// What changed for an open page: new posts, changed ones and those to take off it. Asking
/// is no visit and moves nothing of the reader's feed.
pub async fn updates(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Watching>,
) -> laravel::Result<Json<sync::Delta>> {
    let since = form
        .since
        .parse()
        .ok()
        .and_then(|since| laravel::time::Timestamp::from_microsecond(since).ok());
    let Some(since) = since.filter(|_| form.shown.len() <= sync::MAX_SHOWN) else {
        let mut errors = InvalidInput::new();
        errors.add("since", laravel::lang::get!("feed.too_many"));
        return Err(errors.into());
    };
    let value = |value: Option<String>| value.unwrap_or_default();
    let set = chosen(user.id, form.set.as_deref().unwrap_or_default()).await?;
    let check = sync::Check {
        tab: asked_tab(form.tab.as_deref(), set.as_ref()),
        filters: Filters {
            source: value(form.source),
            format: value(form.format),
            period: value(form.period),
            read: value(form.read),
            language: value(form.language),
            zone: value(form.zone),
            set: value(form.set),
        },
        after: form.after,
        since,
        shown: form.shown,
        reveal: form.reveal,
    };

    let scope = Scope::reading(user.id, rules_apply(&session), set).await?;

    Ok(Json(sync::check(&scope, check).await?))
}
