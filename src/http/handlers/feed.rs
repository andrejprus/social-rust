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
use crate::domain::feed::{Tab, prefs, reads, sync};
use crate::domain::friends;
use crate::domain::posts::LANGUAGES;
use crate::models::User;

/// Remembers the feed last chosen on this device, where the reader asked for that.
const DEVICE_TAB: &str = "feed_tab";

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
    /// A post a link from elsewhere points at.
    post: Option<String>,
    /// Opens the feed on a day, `YYYY-MM-DD`.
    date: Option<String>,
    /// Opens the feed at a post, to come back to it after a jump.
    at: Option<String>,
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

/// What the page says of the reader's rules: how much they keep out here, and whether they
/// are set aside.
async fn rules_told(scope: &Scope, tab: Tab, filters: &Filters, applied: bool) -> laravel::Result<Value> {
    let (skipped, first) = window::skipped(scope, tab, filters).await?;
    let off = !applied && !crate::domain::feed::rules::active(scope.viewer).await?.is_empty();

    Ok(json!({ "skipped": skipped, "first": first, "off": off }))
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
    // After publishing the reader has to find the post here, whatever slice was kept.
    let published = super::posts::published_notice(user.id, &session).await?;
    let fresh = reading.fresh.is_some() || published.is_some();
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
    let rules = rules_apply(&session);
    let scope = Scope::with_rules(user.id, rules).await?;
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
        && reading.post.is_none();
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
    let ranged = !filters.active() && settings.order_by == "newest";
    let window_of = json!({
        // A page that starts elsewhere is another list; the pages after it are the same one.
        "key": format!(
            "{tab}.{slice}.{day}.{at}.{source}.{format}.{period}.{read}.{language}",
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
    });

    let page = inertia::render(
        "Feed/Index",
        props! {
            posts => inertia::scroll_with(async move || -> laravel::Result<Posts> {
                let scope = Scope::with_rules(viewer, rules).await?;
                let found = window::page(&scope, tab, &narrowing, cursor, arrangement).await?;
                let empty = match found.items.is_empty() && first_page {
                    true => Some(window::why_empty(&scope, tab, &narrowing, cursor.slice).await?),
                    false => None,
                };

                Ok(Posts {
                    data: found.items,
                    empty,
                    remaining: found.remaining,
                    // Paging down, what is above the page includes what the reader already holds.
                    above: found.above.filter(|_| first_page || cursor.newer),
                    oldest: found.oldest,
                    current,
                    previous: found.previous.map(|previous| previous.encode()),
                    next: found.next.map(|next| next.encode()),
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
    session: Session,
    Query(reading): Query<Reading>,
) -> laravel::Result<Json<Value>> {
    let tab = reading.tab.as_deref().and_then(Tab::parse).unwrap_or_default();
    let scope = Scope::with_rules(user.id, rules_apply(&session)).await?;
    let count = window::count(&scope, tab, &reading.filters()).await?;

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
    reads::report(
        user.id,
        reads::Report {
            seen: form.posts,
            read: form.read,
            position: form.position,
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
    let check = sync::Check {
        tab: form.tab.as_deref().and_then(Tab::parse).unwrap_or_default(),
        filters: Filters {
            source: value(form.source),
            format: value(form.format),
            period: value(form.period),
            read: value(form.read),
            language: value(form.language),
            zone: value(form.zone),
        },
        after: form.after,
        since,
        shown: form.shown,
        reveal: form.reveal,
    };

    let scope = Scope::with_rules(user.id, rules_apply(&session)).await?;

    Ok(Json(sync::check(&scope, check).await?))
}
