//! Writing, listing and reading posts. The composer's submissions are all one shape.

use laravel::auth::Auth;
use laravel::db::col;
use laravel::http::{Request, UploadedFile};
use laravel::inertia::{self, Page, Prop, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use super::comments::ThreadQuery;
use crate::config::posts::PostsConfig;
use crate::domain::comments;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::friends::{PersonSummary, list as friend_list};
use crate::domain::login::internal_path;
use crate::domain::posts::audience::{self, Choice, ChoiceError, Reach};
use crate::domain::posts::blocks;
use crate::domain::posts::content::{self, Block, ContentError, PollFault};
use crate::domain::posts::list::{self, Filters};
use crate::domain::posts::share::{self, Opened};
use crate::domain::posts::write::{self, Saved, Submission, Target, Undone, Uploaded};
use crate::domain::posts::{self, life, view};
use crate::domain::posts::{coauthors, expiry, schedule};
use crate::domain::{circles, media, onboarding};
use crate::models::{Audience, MediaAsset, Post, PostAttachment, PostStage, User};

/// Where the newest publication is kept for the page that follows it.
pub const PUBLISHED: &str = "published_post";
/// Longer than any share menu sends.
const SHARED_MAX: usize = 4000;

#[laravel::input]
pub struct ChoiceInput {
    audience: String,
    comment: String,
    #[serde(default)]
    include_people: Vec<u64>,
    #[serde(default)]
    exclude_people: Vec<u64>,
    #[serde(default)]
    include_circles: Vec<u64>,
    #[serde(default)]
    exclude_circles: Vec<u64>,
    #[serde(default)]
    keep_members: bool,
    #[serde(default)]
    allow_embed: bool,
    #[serde(default)]
    allow_reposts: bool,
    #[serde(default)]
    indexable: bool,
    #[serde(default)]
    in_catalog: bool,
}

impl ChoiceInput {
    pub(super) fn choice(&self) -> laravel::Result<Choice> {
        let (Some(audience), Some(comment)) = (Audience::parse(&self.audience), Audience::parse(&self.comment)) else {
            return Err(invalid("choice", lang::get!("posts.unknown_audience")));
        };

        Ok(Choice {
            audience,
            comment,
            include_people: self.include_people.clone(),
            exclude_people: self.exclude_people.clone(),
            include_circles: self.include_circles.clone(),
            exclude_circles: self.exclude_circles.clone(),
            allow_embed: self.allow_embed,
            allow_reposts: self.allow_reposts,
            indexable: self.indexable,
            in_catalog: self.in_catalog,
        })
    }

    pub(super) fn keeps_members(&self) -> bool {
        self.keep_members
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Compose {
    /// The composer's own key; only read when the post is new.
    #[validate(max_length(64))]
    client_id: Option<String>,
    version: Option<i64>,
    #[serde(default)]
    blocks: Vec<Value>,
    choice: ChoiceInput,
    #[validate(max_length(8))]
    language: Option<String>,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    publish: bool,
    /// In whose name; only one's own for now.
    #[serde(rename = "as")]
    #[validate(max_length(32))]
    identity: Option<String>,
    #[serde(default)]
    confirm_widening: bool,
    #[validate(max_length(64))]
    fingerprint: Option<String>,
    /// The text as it was before a large paste or a clearing.
    before: Option<Vec<Value>>,
    /// The text the composer last had acknowledged, to merge a late save from.
    base: Option<Vec<Value>>,
    #[validate(max_length(500))]
    from: Option<String>,
}

impl Compose {
    pub(super) fn client_id(&self) -> Option<&str> {
        self.client_id.as_deref()
    }

    pub(super) fn version(&self) -> i64 {
        self.version.unwrap_or_default()
    }

    pub(super) fn blocks(&self) -> laravel::Result<Vec<Block>> {
        blocks_of(&self.blocks)
    }

    pub(super) fn base(&self) -> laravel::Result<Option<Vec<Block>>> {
        self.base.as_deref().map(blocks_of).transpose()
    }

    /// What is to be written, publishing or not.
    pub(super) fn submission(self, publish: bool) -> laravel::Result<Submission> {
        Ok(Submission {
            blocks: blocks_of(&self.blocks)?,
            choice: self.choice.choice()?,
            keep_members: self.choice.keeps_members(),
            language: self.language.unwrap_or_default(),
            topics: self.topics,
            publish,
            confirmed: self.confirm_widening,
            fingerprint: self.fingerprint,
            before: self.before.as_deref().map(blocks_of).transpose()?,
        })
    }
}

#[laravel::query]
pub struct Opening {
    #[serde(rename = "as")]
    identity: Option<String>,
    from: Option<String>,
    title: Option<String>,
    text: Option<String>,
    url: Option<String>,
}

#[laravel::query]
pub struct ListQuery {
    audience: Option<String>,
    format: Option<String>,
    stage: Option<String>,
    from: Option<String>,
    to: Option<String>,
    zone: Option<String>,
    /// Where the next stretch of the list begins.
    cursor: Option<String>,
}

impl ListQuery {
    fn filters(self) -> Filters {
        Filters {
            audience: self.audience.unwrap_or_default(),
            format: self.format.unwrap_or_default(),
            stage: self.stage.unwrap_or_default(),
            from: self.from.unwrap_or_default(),
            to: self.to.unwrap_or_default(),
            zone: self.zone.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Picture {
    #[validate(required, max_length(64))]
    client_id: String,
    #[validate(max_length(32))]
    post: Option<String>,
    #[validate(required, max_length(32))]
    key: String,
    #[validate(
        required,
        image,
        mimes("jpg", "png", "webp"),
        max_kilobytes(8192),
        label = "attribute.image"
    )]
    image: UploadedFile,
    #[validate(max_length(500))]
    from: Option<String>,
}

#[laravel::query]
pub struct Shared {
    share: Option<String>,
}

pub(super) fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

/// The page the composer goes back to: only ever one of this application.
fn safe(from: Option<&str>) -> Option<String> {
    from.and_then(|from| internal_path(from, ""))
}

pub(super) fn content_error(error: ContentError) -> laravel::Error {
    let config = laravel::config();
    let limits = config.section::<PostsConfig>();
    let message = match error {
        ContentError::Empty => lang::get!("posts.empty"),
        ContentError::TooLong(length) => lang::get!(
            "posts.too_long",
            count = length.saturating_sub(limits.max_chars),
            max = limits.max_chars
        ),
        ContentError::TooManyBlocks => lang::get!("posts.too_many_blocks", max = content::MAX_BLOCKS),
        ContentError::TooManyImages => lang::get!("posts.too_many_images", max = limits.max_images),
        ContentError::Invalid => lang::get!("posts.invalid_content"),
        ContentError::Poll(PollFault::Question) => lang::get!("poll.needs_question"),
        ContentError::Poll(PollFault::Label) => lang::get!("poll.needs_label"),
        ContentError::Poll(PollFault::Options) => lang::get!("poll.needs_options"),
        ContentError::Poll(PollFault::Most) => lang::get!("poll.bad_max"),
        ContentError::Poll(PollFault::Scale) => lang::get!("poll.bad_scale"),
        ContentError::Poll(PollFault::Hidden) => lang::get!("poll.hidden_needs_end"),
    };

    invalid("blocks", message)
}

pub(super) fn choice_error(error: ChoiceError) -> laravel::Error {
    invalid(
        "choice",
        match error {
            ChoiceError::UnknownCircle => lang::get!("posts.unknown_circle"),
            ChoiceError::UnknownPerson => lang::get!("posts.unknown_person"),
            ChoiceError::TooMany => lang::get!("posts.too_many_named"),
        },
    )
}

pub(super) fn widening_error(reach: Reach) -> laravel::Error {
    let message = if reach.signed_out {
        lang::get!("posts.widens_signed_out", count = reach.members)
    } else {
        lang::get!("posts.widens", count = reach.members)
    };

    invalid("confirm_widening", message)
}

/// The blocks as sent. Anything that is not one of the known kinds is refused as a whole.
pub(super) fn blocks_of(input: &[Value]) -> laravel::Result<Vec<Block>> {
    input
        .iter()
        .map(|block| serde_json::from_value::<Block>(block.clone()).map_err(|_| content_error(ContentError::Invalid)))
        .collect()
}

/// Which kinds of block may stand where, for the palette.
pub(super) fn block_rules() -> Value {
    json!({ "root": content::ROOT_BLOCKS, "column": content::COLUMN_BLOCKS })
}

/// Everything the composer offers, for a new post or a draft.
async fn composer(
    user: &User,
    draft: Value,
    named: Vec<PersonSummary>,
    from: Option<String>,
    prefill: String,
) -> laravel::Result<Page> {
    let config = laravel::config();
    let limits = config.section::<PostsConfig>();
    let defaults = audience::cached_default_choice(user.id).await?;
    // Everybody already named is offered in the pickers, so each can be seen and removed.
    let mut people = audience::named_people(user.id, &[&defaults]).await?;
    for person in named {
        if !people.iter().any(|known| known.id == person.id) {
            people.push(person);
        }
    }

    Ok(inertia::render(
        "Posts/Compose",
        props! {
            "draft" => draft,
            "identities" => posts::identities(user),
            "defaults" => defaults,
            "named" => people,
            "circles" => circles::choices(user.id).await?,
            "friends" => friend_list::choices(user.id).await?,
            "topics" => onboarding::offered_interests(),
            "languages" => posts::LANGUAGES,
            "maxChars" => limits.max_chars,
            "maxImages" => limits.max_images,
            "blockUses" => blocks::frequent(user.id).await?,
            "blockRules" => block_rules(),
            "from" => from,
            "prefill" => prefill,
            "clientId" => laravel::str::random(24),
        },
    ))
}

/// Where the composer was opened from: what the address says, else the page that linked to it.
fn opened_from(from: Option<&str>, request: &Request) -> Option<String> {
    safe(from).or_else(|| {
        request
            .header("referer")
            .and_then(|referer| internal_path(referer, &request.origin()))
            .filter(|path| !path.starts_with("/posts/create"))
    })
}

pub async fn create(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<Opening>,
    request: Request,
) -> laravel::Result<Page> {
    ensure_can_publish(&user)?;
    // A name one may not write under is simply not preselected.
    let asked = query
        .identity
        .filter(|key| posts::identities(&user).iter().any(|it| it.key == *key));
    // Text from the system's share menu is only filled in, never published by itself.
    let shared: Vec<String> = [query.title, query.text, query.url]
        .into_iter()
        .flatten()
        .filter(|part| !part.trim().is_empty())
        .collect();
    let prefill: String = shared.join("\n\n").chars().take(SHARED_MAX).collect();
    let resume = write::latest_draft(user.id)
        .await?
        .map(|post| json!({ "id": post.public_id, "excerpt": list::excerpt(&post.plain_text), "updatedAt": post.updated_at }));
    let from = opened_from(query.from.as_deref(), &request);
    let page = composer(&user, Value::Null, Vec::new(), from, prefill).await?;

    Ok(page.with("resume", resume).with("identity", asked))
}

async fn draft_value(post: &Post) -> laravel::Result<Value> {
    let Some(view) = view::view(post, Some(post.author_id), None).await? else {
        laravel::abort!(404);
    };

    Ok(json!({
        "id": view.id,
        "version": post.version,
        "clientId": post.client_id,
        "blocks": view::source(post).await?,
        // Pictures uploaded and not yet named by a saved block.
        "pictures": view::pictures(post, None).await?,
        "choice": audience::stored(post).await?,
        "language": view.language,
        "topics": view.topics,
        // Why it did not go out at its time.
        "scheduleProblem": post.schedule_problem,
        "linkCard": view.link_card,
    }))
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Query(query): Query<Opening>,
) -> laravel::Result<Response> {
    ensure_can_publish(&user)?;
    let Some(post) = posts::owned(user.id, &id).await? else {
        laravel::abort!(404);
    };
    match post.stage {
        PostStage::Published => return super::post_life::correcting(&post).await,
        PostStage::Draft | PostStage::Shelved => {}
        // Taken off the schedule before it is written on; the post page offers that.
        PostStage::Scheduled | PostStage::Archived | PostStage::Trashed => {
            return Ok(Redirect::to(format!("/posts/{id}")).into_response());
        }
    }
    let draft = draft_value(&post).await?;
    let named = audience::named_people(user.id, &[&audience::stored(&post).await?]).await?;

    Ok(
        composer(&user, draft, named, safe(query.from.as_deref()), String::new())
            .await?
            .into_response(),
    )
}

/// The composer of a stored draft, keeping where the author came from.
fn editing(public_id: &str, from: Option<String>) -> Redirect {
    let target = Redirect::to(format!("/posts/{public_id}/edit"));
    match from {
        Some(from) => target.with_query([("from", from)]),
        None => target,
    }
}

async fn submit(user: &User, target: Target, form: Compose) -> laravel::Result<Redirect> {
    ensure_can_publish(user)?;
    if form
        .identity
        .as_deref()
        .is_some_and(|key| !posts::identities(user).iter().any(|identity| identity.key == key))
    {
        laravel::abort!(403);
    }
    let from = safe(form.from.as_deref());
    let publish = form.publish;
    let submission = form.submission(publish)?;

    match write::save(user.id, target, submission).await? {
        Saved::Done {
            public_id,
            published: true,
            ..
        } => Ok(Redirect::to(from.unwrap_or_else(|| "/feed".to_owned()))
            .with(PUBLISHED, public_id)
            .with("status", lang::get!("flash.post_published"))),
        Saved::Done { public_id, .. } => Ok(editing(&public_id, from).with("status", lang::get!("flash.draft_saved"))),
        Saved::NotFound => laravel::abort!(404),
        Saved::Stale => Err(invalid("version", lang::get!("posts.stale"))),
        Saved::Published => Err(invalid("version", lang::get!("posts.already_published"))),
        Saved::Scheduled => Err(invalid("version", lang::get!("schedule.locked"))),
        Saved::Content(error) => Err(content_error(error)),
        Saved::Audience(error) => Err(choice_error(error)),
        Saved::UnknownTopic => Err(invalid("topics", lang::get!("follow.unknown_topic"))),
        Saved::Media => Err(invalid("blocks", lang::get!("posts.picture_unusable"))),
        Saved::Widens(reach) => Err(widening_error(reach)),
        Saved::Changed => Err(invalid("fingerprint", lang::get!("posts.preview_changed"))),
        Saved::AwaitingCoauthors => Err(invalid("blocks", lang::get!("schedule.problem_coauthor"))),
        Saved::Ended => Err(invalid("blocks", lang::get!("schedule.problem_ended"))),
    }
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Compose>) -> laravel::Result<Redirect> {
    let Some(client_id) = form.client_id.clone() else {
        return Err(invalid("client_id", lang::get!("posts.invalid_content")));
    };

    submit(&user, Target::New(client_id), form).await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Compose>,
) -> laravel::Result<Redirect> {
    let version = form.version.unwrap_or_default();

    submit(&user, Target::Existing(id, version), form).await
}

/// Takes a fresh publication back into a draft.
pub async fn unpublish(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    match write::undo(user.id, &id).await? {
        Undone::Done => Ok(Redirect::to(format!("/posts/{id}/edit")).with("status", lang::get!("flash.post_undone"))),
        Undone::NotFound => laravel::abort!(404),
        Undone::TooLate => Err(invalid("undo", lang::get!("posts.undo_late"))),
    }
}

pub async fn store_picture(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Picture>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let well_formed = form
        .key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !well_formed {
        return Err(content_error(ContentError::Invalid));
    }
    let bytes = form.image.bytes().await?.to_vec();
    let added = write::add_picture(user.id, &form.client_id, form.post.as_deref(), &form.key, bytes).await?;

    match added {
        Uploaded::Done(public_id) => Ok(editing(&public_id, safe(form.from.as_deref()))),
        Uploaded::NotFound => laravel::abort!(404),
        Uploaded::Published => Err(invalid("image", lang::get!("posts.already_published"))),
        Uploaded::Scheduled => Err(invalid("image", lang::get!("schedule.locked"))),
        Uploaded::TooMany => Err(content_error(ContentError::TooManyImages)),
        Uploaded::Unreadable => Err(invalid("image", lang::get!("posts.picture_unreadable"))),
    }
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(query): Query<ListQuery>) -> laravel::Result<Page> {
    let cursor = query.cursor.clone();
    let filters = query.filters();
    let (author, narrowed) = (user.id, filters.clone());

    Ok(inertia::render(
        "Posts/Index",
        props! {
            posts => inertia::scroll_with(async move || list::list(author, &narrowed, cursor).await)
                .match_on("data.id")
                .rescue(),
            "total" => list::total(user.id).await?,
            "filters" => filters,
            "pins" => life::pinned(user.id).await?,
        },
    ))
}

pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ListQuery>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "count": list::count(user.id, &query.filters()).await? })))
}

/// Nothing of a post that is not open to everyone may stay in a cache, and only an open post
/// whose author agreed is listed by search engines.
async fn guarded(post: &Post, response: impl IntoResponse, shared: bool) -> laravel::Result<Response> {
    let public = !shared && audience::can_read(post, None).await?;
    let mut response = response.into_response();
    if !public {
        response = response.with_header("cache-control", "private, no-store");
    }
    if shared || !share::indexable(post).await? {
        response = response.with_header("x-robots-tag", "noindex");
    }

    Ok(response)
}

/// What the author of a scheduled post is shown about its time.
fn planned(post: &Post) -> Option<Value> {
    let (PostStage::Scheduled, Some(at)) = (post.stage, post.scheduled_at) else {
        return None;
    };
    let zone = post.scheduled_zone.as_deref().unwrap_or("UTC");
    let (date, time) = schedule::local(at, zone)?;

    Some(json!({ "at": at, "zone": zone, "date": date, "time": time, "problem": post.schedule_problem }))
}

/// What the author is shown about the end of their post, and the posts it can point to.
async fn ending(post: &Post) -> laravel::Result<Value> {
    let options = Post::query()
        .filter(Post::author_id.eq(post.author_id))
        .filter(col("posts.stage").eq("published"))
        .filter(col("posts.id").ne(post.id))
        .order_by(Post::id.desc())
        .limit(50)
        .get()
        .await?;
    let chosen = match post.replacement_post_id {
        Some(id) => Post::find(id).await?.map(|next| next.public_id),
        None => None,
    };

    Ok(json!({
        "at": post.expires_at,
        "soon": expiry::ending_soon(post),
        "ended": expiry::ended(post),
        "replacement": chosen,
        "options": options
            .iter()
            .filter(|other| !expiry::ended(other))
            .map(|other| json!({ "id": other.public_id, "excerpt": list::excerpt(&other.plain_text) }))
            .collect::<Vec<_>>(),
    }))
}

/// Who signs the post, as its author and the people asked see it.
async fn signing(post: &Post, viewer: Option<u64>) -> laravel::Result<Option<Value>> {
    let Some(viewer) = viewer else {
        return Ok(None);
    };
    let own = viewer == post.author_id;
    let people = coauthors::signers(post, viewer).await?;
    let mine = people
        .iter()
        .find(|signer| signer.person.id == viewer)
        .map(|signer| signer.state);
    if !own && mine.is_none() {
        return Ok(None);
    }
    let open = matches!(post.stage, PostStage::Draft | PostStage::Shelved | PostStage::Scheduled);
    // A change after publication asks the co-author once more.
    let again = !own && post.stage == PostStage::Published && mine == Some("invited");
    let candidates = if own && open {
        coauthors::candidates(viewer).await?
    } else {
        Vec::new()
    };

    Ok(Some(json!({
        "people": people,
        "mine": mine,
        "me": viewer,
        "open": open,
        "again": again,
        "candidates": candidates,
        "version": post.version,
        "mark": coauthors::current_mark(post).await?,
    })))
}

async fn reading(
    post: &Post,
    viewer: Option<u64>,
    token: Option<&str>,
    thread: Option<(Prop, Prop)>,
) -> laravel::Result<Page> {
    let Some(view) = view::view(post, viewer, token).await? else {
        laravel::abort!(404);
    };
    let own = viewer == Some(post.author_id);
    let end = if own && post.stage != PostStage::Archived {
        Some(ending(post).await?)
    } else {
        None
    };
    // Not through a temporary link, which opens the post and nothing about it.
    let signers = if token.is_none() {
        signing(post, viewer).await?
    } else {
        None
    };

    let discussed = thread.is_some();
    let page = inertia::render(
        "Posts/Show",
        props! {
            "post" => view,
            "own" => own,
            "shared" => token.is_some(),
            "undoUntil" => own.then_some(post.announce_at).flatten().filter(|_| write::can_undo(post)),
            "audience" => own.then(|| post.audience.clone()),
            "schedule" => own.then(|| planned(post)).flatten(),
            "version" => own.then_some(post.version),
            "expiry" => end,
            "signing" => signers,
            "pinned" => life::is_pinned(post),
            "pins" => if own { life::pinned(post.author_id).await? } else { Vec::new() },
            "maxPins" => laravel::config().section::<PostsConfig>().max_pins,
            "serverTime" => laravel::now().timestamp(),
            "discussed" => discussed,
        },
    );

    Ok(match thread {
        Some((meta, roots)) => page.with("thread", meta).with("roots", roots),
        None => page,
    })
}

fn unavailable(reason: Option<&str>, replacement: Option<String>) -> Response {
    inertia::render(
        "Posts/Unavailable",
        props! { "reason" => reason, "replacement" => replacement },
    )
    .into_response()
    .with_status(410)
    .with_header("cache-control", "private, no-store")
    .with_header("x-robots-tag", "noindex")
}

/// The answer for a post that is not to be opened: whoever could read it is told that it was
/// put away or deleted, and everybody else gets the page of an address never used.
pub(super) async fn missing(post: &Post, viewer: Option<u64>) -> laravel::Result<Response> {
    let Some(why) = life::gone(post, viewer).await? else {
        laravel::abort!(404);
    };

    Ok(unavailable(
        Some(why.as_str()),
        expiry::replacement(post, viewer).await?,
    ))
}

/// The permanent address. A post one may not read answers as one that does not exist.
pub async fn show(
    auth: Auth<User>,
    session: Session,
    Params(id): Params<String>,
    Query(query): Query<ThreadQuery>,
) -> laravel::Result<Response> {
    let viewer = auth.user().await?.map(|user| user.id);
    let Some(post) = posts::find(&id).await? else {
        laravel::abort!(404);
    };
    // Somebody asked to sign the post reads it before it is out.
    if !audience::can_read(&post, viewer).await? && !coauthors::can_preview(&post, viewer).await? {
        return missing(&post, viewer).await;
    }
    // Replies are for signed-in readers of the post, not for one asked to sign it first.
    let thread = match viewer {
        Some(viewer) if comments::access_to(viewer, post.clone()).await?.is_some() => {
            let written = session.get::<u64>(super::comments::WRITTEN);
            Some(super::comments::props(viewer, &post, &query, written))
        }
        _ => None,
    };
    let page = reading(&post, viewer, None, thread).await?;

    guarded(&post, page, false).await
}

/// A post opened by a temporary link of its author.
pub async fn shared(auth: Auth<User>, Params(token): Params<String>) -> laravel::Result<Response> {
    let viewer = auth.user().await?.map(|user| user.id);
    let post = match share::open(&token, viewer).await? {
        Opened::Post(post) => post,
        // A link that once worked says only that there is nothing to see any more.
        Opened::Gone => return Ok(unavailable(None, None)),
        Opened::Unknown => laravel::abort!(404),
    };
    let page = reading(&post, viewer, Some(&token), None).await?;

    guarded(&post, page, true).await
}

/// The bare post for another site's frame, always as a signed-out visitor sees it.
pub async fn embed(Params(id): Params<String>) -> laravel::Result<Response> {
    let Some(post) = posts::find(&id).await? else {
        laravel::abort!(404);
    };
    if !share::embeddable(&post).await? {
        laravel::abort!(404);
    }
    let Some(view) = view::view(&post, None, None).await? else {
        laravel::abort!(404);
    };
    let response = inertia::render("Posts/Embed", props! { "post" => view })
        .into_response()
        // Only this address may be framed elsewhere; browsers obey this over X-Frame-Options.
        .with_header("content-security-policy", "frame-ancestors *")
        .with_header("cache-control", "no-store")
        .with_header("x-robots-tag", "noindex");

    Ok(response)
}

/// A picture of a post, to whoever may read the post.
pub async fn picture(
    auth: Auth<User>,
    Params((id, attachment)): Params<(String, u64)>,
    Query(query): Query<Shared>,
) -> laravel::Result<Response> {
    let viewer = auth.user().await?.map(|user| user.id);
    let Some(post) = posts::find(&id).await? else {
        laravel::abort!(404);
    };
    let allowed = match query.share.as_deref() {
        Some(token) if share::opens(token, &post, viewer).await? => true,
        _ => audience::can_read(&post, viewer).await? || coauthors::can_preview(&post, viewer).await?,
    };
    if !allowed {
        laravel::abort!(404);
    }
    let Some(row) =
        PostAttachment::first_where(PostAttachment::id.eq(attachment) & PostAttachment::post_id.eq(post.id)).await?
    else {
        laravel::abort!(404);
    };
    let Some(asset) = MediaAsset::find(row.media_asset_id).await? else {
        laravel::abort!(404);
    };
    // A narrowed audience must not keep showing from a cache.
    Ok(media::file(&asset)?
        .with_header("cache-control", "private, no-cache")
        .into_response())
}

/// When a post was published, for the notice on the page after publishing.
pub async fn published_notice(user: u64, session: &Session) -> laravel::Result<Option<Value>> {
    let Some(id) = session.get::<String>(PUBLISHED) else {
        return Ok(None);
    };
    let Some(post) = posts::owned(user, &id).await? else {
        return Ok(None);
    };
    let until: Option<Timestamp> = post.announce_at.filter(|_| write::can_undo(&post));

    Ok(Some(json!({ "id": post.public_id, "undoUntil": until })))
}
