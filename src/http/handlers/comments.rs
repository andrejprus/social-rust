//! Replies under a post: writing, changing, taking back and reading them.

use laravel::auth::Auth;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Prop, ProvidesScrollMetadata, ScrollMetadata};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::posts::invalid;
use crate::domain::comments::thread::{self, Cursor, Roots, Wanted};
use crate::domain::comments::write::{self, Draft, Picked, Refused};
use crate::domain::comments::{self, Access, Closed, MAX_BODY, reads};
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::media;
use crate::models::{Post, User};

/// The reply just written, for the page that follows it.
pub const WRITTEN: &str = "comment_new";

/// What of the thread a post's page asks for.
#[laravel::query]
pub struct ThreadQuery {
    order: Option<String>,
    cursor: Option<String>,
    focus: Option<u64>,
    /// Two replies whose writers are to be shown talking.
    between: Option<String>,
    /// A reply just stored, to be on the page with its branch.
    written: Option<u64>,
}

impl ThreadQuery {
    fn wanted(&self, highlight: Option<u64>) -> Wanted {
        Wanted {
            newest_first: self.order.as_deref() == Some("newest_first"),
            cursor: self.cursor.as_deref().and_then(Cursor::decode),
            focus: self.focus,
            highlight: highlight.or(self.written),
            between: self.between.as_deref().and_then(|pair| {
                let (one, other) = pair.split_once('.')?;
                Some((one.parse().ok()?, other.parse().ok()?))
            }),
        }
    }

    /// An address that names a reply is to show it at once.
    fn named(&self) -> bool {
        self.focus.is_some() || self.between.is_some() || self.cursor.is_some() || self.written.is_some()
    }
}

impl ProvidesScrollMetadata for Roots {
    fn scroll_metadata(&self) -> ScrollMetadata {
        ScrollMetadata::cursors("cursor", None, self.next.clone(), self.current.clone())
    }
}

async fn opened(viewer: u64, post: Post) -> laravel::Result<Access> {
    match comments::access_to(viewer, post).await? {
        Some(access) => Ok(access),
        None => Err(laravel::abort(404)),
    }
}

/// The two props of a post's page: what the thread says of itself, and its branches a page at
/// a time. Both wait until the page asks, unless its address names a reply.
pub(super) fn props(viewer: u64, post: &Post, query: &ThreadQuery, highlight: Option<u64>) -> (Prop, Prop) {
    let wanted = query.wanted(highlight);
    let listed = post.clone();
    let told = post.clone();
    let mut meta = inertia::lazy(async move || -> laravel::Result<thread::Meta> {
        thread::meta(&opened(viewer, told).await?, wanted).await
    })
    .rescue();
    let mut roots = inertia::scroll_with(async move || -> laravel::Result<Roots> {
        thread::roots(&opened(viewer, listed).await?, wanted).await
    })
    .match_on("data.id")
    .rescue();
    if !query.named() && highlight.is_none() {
        meta = meta.optional();
        roots = roots.optional();
    }

    (meta, roots)
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewComment {
    #[validate(required, max_length(64))]
    client_token: String,
    body: Option<String>,
    parent: Option<u64>,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    anonymous: bool,
    #[serde(default)]
    question: bool,
    /// Handles named besides those in the text, one after another.
    #[validate(max_length(400))]
    handles: Option<String>,
    quote_source: Option<u64>,
    #[validate(max_length(4000))]
    quote_text: Option<String>,
    #[serde(default)]
    quote_short: bool,
    #[validate(image, mimes("jpg", "png", "webp"), max_kilobytes(8192), label = "attribute.image")]
    image: Option<UploadedFile>,
    #[validate(max_length(200))]
    image_alt: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    body: Option<String>,
    #[validate(max_length(200))]
    note: Option<String>,
    #[validate(required)]
    version: i64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Read {
    #[validate(required)]
    ids: Vec<u64>,
}

/// How a branch is left as a whole, or which replies inside it are folded.
#[laravel::input]
#[validate(authenticated)]
pub struct Fold {
    #[validate(max_length(10))]
    view: Option<String>,
    folded: Option<Vec<u64>>,
}

#[laravel::query]
pub struct Since {
    after: Option<u64>,
    parent: Option<u64>,
    order: Option<String>,
}

fn refused(refusal: Refused) -> laravel::Error {
    let (field, message) = match refusal {
        Refused::Empty => ("body", lang::get!("comments.empty")),
        Refused::TooLong(over) => ("body", lang::get!("comments.too_long", count = over, max = MAX_BODY)),
        Refused::Closed(Closed::Post) => ("body", lang::get!("comments.closed_post")),
        Refused::Closed(Closed::Audience) => ("body", lang::get!("comments.closed_audience")),
        Refused::Closed(Closed::NotYet) => ("body", lang::get!("comments.closed_not_yet")),
        Refused::Closed(Closed::Ended) => ("body", lang::get!("comments.closed_ended")),
        Refused::Closed(Closed::Mentioned) => ("body", lang::get!("comments.closed_mentioned")),
        Refused::Closed(Closed::Unconfirmed) => ("body", lang::get!("comments.closed_unconfirmed")),
        Refused::Closed(Closed::Questionnaire) => ("body", lang::get!("comments.closed_questionnaire")),
        Refused::Parent => ("parent", lang::get!("comments.parent_gone")),
        Refused::Quote => ("quote_text", lang::get!("comments.quote_missing")),
        Refused::Image => ("image", lang::get!("comments.bad_image")),
        Refused::Repeated => ("client_token", lang::get!("comments.repeated")),
        Refused::Stale => ("version", lang::get!("comments.stale")),
    };

    invalid(field, message)
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
    Valid(form): Valid<NewComment>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let Some(access) = comments::access(user.id, &post).await? else {
        laravel::abort!(404);
    };
    let image = match &form.image {
        Some(image) => Some(image.bytes().await?.to_vec()),
        None => None,
    };
    let draft = Draft {
        client_token: form.client_token.clone(),
        body: form.body.clone().unwrap_or_default(),
        parent: form.parent,
        private: form.private,
        anonymous: form.anonymous,
        question: form.question,
        handles: form
            .handles
            .as_deref()
            .unwrap_or_default()
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|handle| !handle.is_empty())
            .map(str::to_owned)
            .collect(),
        quote: form.quote_text.clone().map(|text| Picked {
            source: form.quote_source,
            text,
            short: form.quote_short,
        }),
        image,
        image_alt: form.image_alt.clone().unwrap_or_default(),
    };
    match write::create(&access, draft).await? {
        Ok(id) => Ok(Redirect::back().with(WRITTEN, id)),
        Err(refusal) => Err(refused(refusal)),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Change>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let Some((access, comment)) = comments::find(user.id, id).await? else {
        laravel::abort!(404);
    };
    laravel::abort_unless(comment.author_id == Some(user.id), 403)?;
    let body = form.body.as_deref().unwrap_or_default();
    let note = form.note.as_deref().unwrap_or_default();
    match write::edit(&access, comment, body, note, form.version).await? {
        Ok(()) => Ok(Redirect::back().with(WRITTEN, id)),
        Err(refusal) => Err(refused(refusal)),
    }
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    match write::delete(user.id, id).await? {
        Some(true) => Ok(Redirect::back().with("status", lang::get!("comments.deleted"))),
        Some(false) => Err(laravel::abort(403)),
        None => Err(laravel::abort(404)),
    }
}

/// The permanent address of a reply: its post, with the reply shown on it.
pub async fn show(auth: Auth<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let viewer = auth.user().await?.map(|user| user.id);
    let Some(viewer) = viewer else {
        laravel::abort!(404);
    };
    let Some((access, _)) = comments::find(viewer, id).await? else {
        laravel::abort!(404);
    };

    Ok(Redirect::to(format!("/posts/{}", access.post.public_id)).with_query([("focus", id.to_string())]))
}

pub async fn picture(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Response> {
    let found = comments::find(user.id, id).await?;
    let Some(path) = found.and_then(|(_, comment)| comment.image_path) else {
        laravel::abort!(404);
    };

    Ok(media::path(&path)?
        .into_response()
        // Who may see it can change at any time.
        .with_header("cache-control", "private, no-store"))
}

/// The replies under one, for a branch that was folded.
pub async fn branch(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Query(query): Query<Since>,
) -> laravel::Result<Json<Value>> {
    let Some((access, _)) = comments::reach(user.id, id).await? else {
        laravel::abort!(404);
    };
    let newest_first = query.order.as_deref() == Some("newest_first");
    let Some(below) = thread::below(&access, id, newest_first, query.after).await? else {
        laravel::abort!(404);
    };

    Ok(Json(json!(below)))
}

/// What a writer is told while typing and before sending.
pub async fn status(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
    Query(query): Query<Since>,
) -> laravel::Result<Json<Value>> {
    let Some(access) = comments::access(user.id, &post).await? else {
        laravel::abort!(404);
    };
    let (added, parent_open) = thread::since(&access, query.after.unwrap_or_default(), query.parent).await?;
    let root = match query.parent {
        Some(id) => access.shown(id).await?.and_then(|parent| parent.root_id),
        None => None,
    };
    let closed = access.closed(root).await?.map(Closed::as_str);

    Ok(Json(
        json!({ "added": added, "parentOpen": parent_open, "closed": closed }),
    ))
}

pub async fn read(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
    Valid(form): Valid<Read>,
) -> laravel::Result<Json<Value>> {
    let Some(access) = comments::access(user.id, &post).await? else {
        laravel::abort!(404);
    };
    reads::mark(&access, &form.ids).await?;

    Ok(Json(json!({ "read": true })))
}

pub async fn next_unread(
    Authenticated(user): Authenticated<User>,
    Params(post): Params<String>,
    Query(query): Query<Since>,
) -> laravel::Result<Json<Value>> {
    let Some(access) = comments::access(user.id, &post).await? else {
        laravel::abort!(404);
    };
    let newest_first = query.order.as_deref() == Some("newest_first");
    let id = reads::next_unread(&access, query.after, newest_first).await?;

    Ok(Json(json!({ "id": id })))
}

pub async fn fold(
    Authenticated(user): Authenticated<User>,
    Params(root): Params<u64>,
    Valid(form): Valid<Fold>,
) -> laravel::Result<Json<Value>> {
    let view = form.view.as_deref();
    let known = view.is_some_and(|view| reads::VIEWS.contains(&view));
    if view.is_some() && !known || view.is_none() && form.folded.is_none() {
        return Err(invalid("view", lang::get!("comments.unknown_view")));
    }
    let Some((access, _)) = comments::reach(user.id, root).await? else {
        laravel::abort!(404);
    };
    if let Some(view) = view
        && !reads::set_view(&access, root, view).await?
    {
        laravel::abort!(404);
    }
    if let Some(folded) = &form.folded
        && !reads::set_folded(&access, root, folded).await?
    {
        laravel::abort!(404);
    }

    Ok(Json(json!({ "view": view })))
}

/// Puts somebody else's reply out of the reader's own sight.
pub async fn hide(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Json<Value>> {
    put_away(user.id, id, true).await
}

pub async fn unhide(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Json<Value>> {
    put_away(user.id, id, false).await
}

async fn put_away(viewer: u64, id: u64, hidden: bool) -> laravel::Result<Json<Value>> {
    let Some((_, comment)) = comments::find(viewer, id).await? else {
        laravel::abort!(404);
    };
    laravel::abort_unless(comment.author_id != Some(viewer), 403)?;
    reads::hide(viewer, id, hidden).await?;

    Ok(Json(json!({ "hidden": hidden })))
}

pub async fn read_branch(
    Authenticated(user): Authenticated<User>,
    Params(root): Params<u64>,
) -> laravel::Result<Json<Value>> {
    let Some((access, _)) = comments::reach(user.id, root).await? else {
        laravel::abort!(404);
    };
    reads::mark_branch(&access, root).await?;

    Ok(Json(json!({ "read": true })))
}
