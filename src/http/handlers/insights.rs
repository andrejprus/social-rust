//! The author's statistics, and the reports readers' screens send for them. The statistics
//! are always the asker's own; a report about a post one may not read is dropped unsaid.

use laravel::auth::Auth;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::domain::insights::filters::{self, Filters};
use crate::domain::insights::{MIN_SEGMENT, SOURCES, ingest, reach, reading};
use crate::models::User;

#[laravel::input]
pub struct SeenInput {
    #[validate(required, max_length(64))]
    id: String,
    #[validate(required, max_length(64))]
    post: String,
    #[validate(required, max_length(16))]
    kind: String,
    #[validate(required, max_length(16))]
    source: String,
    again: Option<bool>,
    after_end: Option<bool>,
}

#[laravel::input]
#[validate(anyone)]
pub struct Views {
    #[validate(required, max_items(50))]
    events: Vec<SeenInput>,
    /// The temporary link the post was opened by.
    #[validate(max_length(200))]
    token: Option<String>,
}

pub async fn views(auth: Auth<User>, Valid(form): Valid<Views>) -> laravel::Result<Json<Value>> {
    let viewer = auth.user().await?.map(|user| user.id);
    let seen = form
        .events
        .into_iter()
        .map(|one| ingest::Seen {
            id: one.id,
            post: one.post,
            kind: one.kind,
            source: one.source,
            again: one.again.unwrap_or(false),
            after_end: one.after_end.unwrap_or(false),
        })
        .collect();
    ingest::views(viewer, seen, form.token).await?;

    // The same answer whatever was taken.
    Ok(Json(json!({ "ok": true })))
}

#[laravel::input]
pub struct ReturnInput {
    chapter: u32,
    count: u32,
}

#[laravel::input]
#[validate(anyone)]
pub struct Visit {
    #[validate(required, max_length(64))]
    session: String,
    #[validate(required, max_length(64))]
    post: String,
    #[validate(required, max_length(16))]
    source: String,
    #[validate(required, max_length(8))]
    mode: String,
    active_ms: i64,
    blocks: i64,
    deepest: i64,
    middle: Option<bool>,
    finished: Option<bool>,
    jumped: Option<bool>,
    first_heading_ms: Option<i64>,
    #[validate(max_items(100))]
    returns: Option<Vec<ReturnInput>>,
    #[validate(max_length(200))]
    token: Option<String>,
}

pub async fn visit(auth: Auth<User>, Valid(form): Valid<Visit>) -> laravel::Result<Json<Value>> {
    let viewer = auth.user().await?.map(|user| user.id);
    let progress = ingest::Progress {
        session: form.session,
        source: form.source,
        mode: form.mode,
        active_ms: form.active_ms,
        blocks: form.blocks,
        deepest: form.deepest,
        middle: form.middle.unwrap_or(false),
        finished: form.finished.unwrap_or(false),
        jumped: form.jumped.unwrap_or(false),
        first_heading_ms: form.first_heading_ms,
        returns: form
            .returns
            .unwrap_or_default()
            .into_iter()
            .map(|back| (back.chapter, back.count))
            .collect(),
    };
    ingest::progress(viewer, &form.post, progress, form.token).await?;

    Ok(Json(json!({ "ok": true })))
}

#[laravel::query]
pub struct Asked {
    period: Option<String>,
    from: Option<String>,
    to: Option<String>,
    compare: Option<String>,
    source: Option<String>,
    format: Option<String>,
    post: Option<String>,
}

impl Asked {
    fn filters(self) -> Filters {
        let text = |value: Option<String>| value.map(|value| value.chars().take(40).collect()).unwrap_or_default();

        Filters {
            period: text(self.period),
            from: text(self.from),
            to: text(self.to),
            compare: text(self.compare),
            source: text(self.source),
            format: text(self.format),
            post: text(self.post),
        }
    }
}

/// The screens of the statistics, side by side; their words are `insights.screen_<key>`.
fn screens() -> Value {
    json!([
        { "key": "reach", "path": "/insights/reach", "icon": "everyone" },
        { "key": "reading", "path": "/insights/reading", "icon": "articles" },
    ])
}

pub async fn index() -> Redirect {
    Redirect::to("/insights/reach")
}

pub async fn reach(Authenticated(user): Authenticated<User>, Query(asked): Query<Asked>) -> laravel::Result<Response> {
    let author = user.id;
    let chosen = asked.filters();
    let (totals, heavy, lower) = (chosen.clone(), chosen.clone(), chosen.clone());

    Ok(inertia::render(
        "Insights/Reach",
        props! {
            "screens" => screens(),
            "filters" => chosen,
            "sources" => SOURCES,
            "choices" => filters::choices(author).await?,
            "minimum" => MIN_SEGMENT,
            "overview" => reach::overview(author, &totals).await?,
            details => inertia::defer(async move || reach::details(author, &heavy).await)
                .group("details")
                .rescue(),
            repeats => inertia::optional(async move || reach::repeats(author, &lower).await),
        },
    )
    .into_response()
    .with_header("cache-control", "private, no-store"))
}

pub async fn reading(
    Authenticated(user): Authenticated<User>,
    Query(asked): Query<Asked>,
) -> laravel::Result<Response> {
    let author = user.id;
    let chosen = asked.filters();
    let (heavy, lower) = (chosen.clone(), chosen.clone());

    Ok(inertia::render(
        "Insights/Reading",
        props! {
            "screens" => screens(),
            "filters" => chosen,
            "sources" => SOURCES,
            "choices" => filters::choices(author).await?,
            "minimum" => MIN_SEGMENT,
            depth => inertia::defer(async move || reading::depth(author, &heavy).await)
                .group("depth")
                .rescue(),
            parts => inertia::optional(async move || reading::parts(author, &lower).await),
        },
    )
    .into_response()
    .with_header("cache-control", "private, no-store"))
}
