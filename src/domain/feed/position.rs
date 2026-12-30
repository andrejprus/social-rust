//! Where a reader stands when the feed opens or pages on: the slice being read, the place in
//! it, the kept list an order is read from and whether an earlier visit is taken up again.

use laravel::time::Timestamp;

use super::rank;
use super::scope::Scope;
use super::window::{self, Cursor, Filters};
use super::{Tab, prefs, ranked, sets};
use crate::domain::{day_start, posts};
use crate::models::{FeedWindow, Post};

/// What the address and the visit ask for.
pub struct Asked<'a> {
    pub cursor: Option<&'a str>,
    /// Opens the feed on a day, `YYYY-MM-DD`.
    pub date: Option<&'a str>,
    /// Opens the feed at a post.
    pub at: Option<&'a str>,
    /// A post a link from elsewhere points at.
    pub post: Option<&'a str>,
    /// The newest is asked for, from the top.
    pub fresh: bool,
    /// The kept list whose positions the reader pinned for this visit.
    pub pinned: Option<String>,
    /// The reader's rules are not set aside.
    pub rules: bool,
}

/// The day a reader jumped to, and the nearest one that has posts.
pub struct Day {
    pub asked: String,
    pub shown: Option<String>,
}

pub struct Position {
    pub scope: Scope,
    pub cursor: Cursor,
    /// Set on the pages after the first one.
    pub paging: Option<Cursor>,
    /// The address named a place in a kept list.
    pub placed: bool,
    pub previous_visit: Option<Timestamp>,
    pub first_visit: bool,
    pub resumed: bool,
    pub setup: rank::Setup,
    /// The list is read from a kept order and not by time.
    pub ordered: bool,
    pub zone: String,
    pub day: Option<Day>,
    /// The kept list being read.
    pub window: Option<FeedWindow>,
    /// Where in the kept list the page starts and ends.
    pub place: (usize, Option<usize>),
    pub pinned: bool,
}

/// The day asked for is not a date.
pub struct BadDate;

/// How the reader's order arranges a list.
pub async fn setup(user: u64, settings: &prefs::Settings) -> laravel::Result<rank::Setup> {
    Ok(rank::Setup {
        ranking: prefs::cached_priorities(user).await?.saved,
        replies: rank::Replies::of(&settings.order_by),
        faves_first: settings.order_by == "faves",
        share: settings.fave_share,
    })
}

pub async fn find(
    user: u64,
    settings: &prefs::Settings,
    tab: Tab,
    set: Option<sets::Resolved>,
    filters: &Filters,
    asked: Asked<'_>,
) -> laravel::Result<Result<Position, BadDate>> {
    let fresh = asked.fresh;
    // Every order but the newest is worked out once and kept; a set is read by time.
    let ordered = settings.order_by != "newest" && tab != Tab::Set;
    let setup = setup(user, settings).await?;
    let asked_place = asked.cursor.filter(|_| ordered).and_then(ranked::decode);
    let placed = asked_place.is_some();
    // A list that is gone is read again from the top.
    let (mut kept, mut place) = match asked_place {
        Some((ref token, from, to)) => match ranked::find(user, token).await? {
            Some(window) => (Some(window), Some((from, to))),
            None => (None, None),
        },
        None => (None, None),
    };
    let paging = match &kept {
        Some(window) => Some(Cursor::start(window.slice_at)),
        None => asked.cursor.filter(|_| !ordered).and_then(Cursor::decode),
    };
    // Paging on is part of the same visit.
    let visit = match paging {
        Some(cursor) => prefs::Visit {
            previous: prefs::find(user).await?.and_then(|row| row.previous_visit_at),
            first: false,
            slice: cursor.slice,
        },
        None => prefs::visit(user, fresh).await?,
    };
    let mut cursor = paging.unwrap_or_else(|| Cursor::start(visit.slice));
    let mut resumed = false;
    let mut scope = Scope::reading(user, asked.rules, set.clone()).await?;
    scope.read_at(cursor.slice).await?;
    // A list made under other rules, mutes or sources holds back what is wanted now, and a
    // place in it says nothing about the list made next: that one is read from its start.
    let mut rebuilt = false;
    if kept
        .as_ref()
        .is_some_and(|window| !ranked::current(window, &scope.stamp()))
    {
        kept = None;
        place = None;
        rebuilt = true;
    }
    // The day or post the reading started at still holds for a list made again.
    let starting = paging.is_none() || rebuilt;
    // What is new in a set is counted from when it was last opened.
    if let Some(set) = &set
        && paging.is_none()
    {
        sets::opened(user, set.id).await?;
    }
    let zone = prefs::find(user).await?.map(|row| row.zone);
    let zone = Some(filters.zone.clone())
        .filter(|zone| prefs::known_zone(zone))
        .or(zone)
        .unwrap_or_else(|| "UTC".to_owned());
    // A day is asked for once; the pages after it carry a cursor.
    let mut day = None;
    if starting
        && let Some(date) = asked.date
    {
        let Some(end) = day_start(date, 1, &zone) else {
            return Ok(Err(BadDate));
        };
        let shown = window::nearest_day(&scope, tab, filters, date, &zone).await?;
        let end = shown
            .as_deref()
            .and_then(|shown| day_start(shown, 1, &zone))
            .unwrap_or(end);
        cursor = Cursor::before(visit.slice, end);
        day = Some(Day {
            asked: date.to_owned(),
            shown,
        });
    }
    if starting
        && let Some(id) = asked.at
        && let Some(post) = posts::find(id).await?
        && window::linked(user, id).await?.is_some()
    {
        cursor = Cursor::from(visit.slice, &post);
    }
    let resume = paging.is_none()
        && !placed
        && day.is_none()
        && asked.at.is_none()
        && settings.open_at == "resume"
        && !fresh
        && !filters.active()
        && tab != Tab::Set
        && asked.post.is_none();
    let last_post = match resume {
        true => prefs::place(user, tab).await?,
        false => None,
    };
    if !ordered
        && let Some(id) = last_post
        && let Some(post) = Post::find(id).await?
        && window::linked(user, &post.public_id).await?.is_some()
    {
        cursor = Cursor::from(visit.slice, &post);
        resumed = true;
    }
    let mut from = 0;
    let mut pinned = None;
    if ordered {
        pinned = asked.pinned;
        if kept.is_none() {
            let key = ranked::list_key(tab, filters, &setup, cursor.after, &scope.stamp());
            // The pinned list, or the one the reading stopped in, while it still exists.
            if !fresh
                && let Some(token) = pinned.as_deref()
                && let Some(window) = ranked::find(user, token).await?
                && window.list_key == key
            {
                kept = Some(window);
            }
            if let Some(id) = last_post {
                // A pinned list stays whether or not it holds the last post read.
                let held = match &kept {
                    Some(window) => Some(window.clone()),
                    None => ranked::latest(user, &key).await?,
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
    let window = match (ordered, kept) {
        (false, _) => None,
        (true, Some(window)) => Some(window),
        (true, None) => Some(ranked::open(&scope, tab, filters, cursor.slice, cursor.after, setup).await?),
    };
    // A kept list is read at its own moment.
    if let Some(window) = &window {
        cursor.slice = window.slice_at;
        scope.read_at(cursor.slice).await?;
    }
    let token = window.as_ref().map(|window| window.token.clone());

    Ok(Ok(Position {
        scope,
        cursor,
        paging,
        placed,
        previous_visit: visit.previous,
        first_visit: visit.first,
        resumed,
        setup,
        ordered,
        zone,
        day,
        window,
        place: place.unwrap_or((from, None)),
        pinned: pinned.is_some() && pinned == token,
    }))
}
