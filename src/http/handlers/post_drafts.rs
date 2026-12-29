//! Unfinished posts. Saving while writing answers with data, so that the page stays as it is;
//! everything else is an ordinary visit.

use laravel::http::StatusCode;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::posts::{Compose, choice_error, content_error, invalid};
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::posts::audience;
use crate::domain::posts::content;
use crate::domain::posts::drafts::{self, Filters, Forked, Named, Restored, Taken};
use crate::domain::posts::write::{self, Saved, Target};
use crate::domain::posts::{self, view};
use crate::models::{Post, PostStage, User};

#[laravel::query]
pub struct ListQuery {
    scope: Option<String>,
    q: Option<String>,
    state: Option<String>,
    sort: Option<String>,
}

impl ListQuery {
    fn filters(self) -> Filters {
        Filters {
            scope: self.scope.unwrap_or_default(),
            q: self.q.unwrap_or_default().chars().take(100).collect(),
            state: self.state.unwrap_or_default(),
            sort: self.sort.unwrap_or_default(),
        }
    }
}

/// How a save made while writing ended. The page stays, so the answer is data.
async fn autosave(user: &User, target: Target, form: Compose) -> laravel::Result<Response> {
    ensure_can_publish(user)?;
    let (seen, mine, base) = (form.version(), form.blocks()?, form.base()?);
    let known = match &target {
        Target::New(client_id) => {
            Post::first_where(Post::author_id.eq(user.id) & Post::client_id.eq(client_id.as_str()))
                .await?
                .map(|post| post.public_id)
        }
        Target::Existing(id, _) => Some(id.clone()),
    };

    match write::save(user.id, target, form.submission(false)?).await? {
        Saved::Done { public_id, version, .. } => {
            let Some(post) = posts::owned(user.id, &public_id).await? else {
                laravel::abort!(404);
            };
            Ok(Json(json!({
                "id": public_id,
                "version": version,
                "savedAt": post.updated_at,
                "pictures": view::pictures(&post, None).await?,
                // As stored: "keep today's members" turns circles into names.
                "choice": audience::stored(&post).await?,
            }))
            .into_response())
        }
        Saved::Stale => {
            let Some(id) = known else {
                laravel::abort!(404);
            };
            let Some(conflict) = drafts::conflict(user.id, &id, seen, base, mine).await? else {
                laravel::abort!(404);
            };
            Ok(Json(json!({ "id": id, "conflict": conflict }))
                .into_response()
                .with_status(StatusCode::CONFLICT))
        }
        Saved::NotFound => laravel::abort!(404),
        Saved::Scheduled => Ok(Json(json!({ "scheduled": true }))
            .into_response()
            .with_status(StatusCode::CONFLICT)),
        Saved::Published => Ok(Json(json!({ "published": true }))
            .into_response()
            .with_status(StatusCode::CONFLICT)),
        Saved::Content(error) => Err(content_error(error)),
        Saved::Audience(error) => Err(choice_error(error)),
        Saved::UnknownTopic => Err(invalid("topics", lang::get!("follow.unknown_topic"))),
        Saved::Media => Err(invalid("blocks", lang::get!("posts.picture_unusable"))),
        // Asked only of a publication.
        Saved::Widens(_) | Saved::Changed | Saved::AwaitingCoauthors | Saved::Ended => laravel::abort!(422),
    }
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Compose>) -> laravel::Result<Response> {
    let Some(client_id) = form.client_id().map(str::to_owned) else {
        return Err(invalid("client_id", lang::get!("posts.invalid_content")));
    };

    autosave(&user, Target::New(client_id), form).await
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Compose>,
) -> laravel::Result<Response> {
    let version = form.version();

    autosave(&user, Target::Existing(id, version), form).await
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(query): Query<ListQuery>) -> laravel::Result<Page> {
    let filters = query.filters();

    Ok(inertia::render(
        "Posts/Drafts",
        props! {
            "drafts" => drafts::list(user.id, &filters).await?,
            "total" => drafts::total(user.id).await?,
            "unused" => drafts::unused(user.id).await?,
            "abandonedDays" => drafts::ABANDONED_DAYS,
            "filters" => filters,
        },
    ))
}

pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<ListQuery>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(
        json!({ "count": drafts::count(user.id, &query.filters()).await? }),
    ))
}

pub async fn free_unused(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let freed = drafts::free_unused(user.id).await?;

    Ok(Redirect::to("/posts/drafts").with("status", lang::get!("flash.pictures_freed", count = freed)))
}

async fn set_aside(user: User, id: String, aside: bool) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !drafts::shelve(user.id, &id, aside).await? {
        laravel::abort!(404);
    }
    let status = if aside {
        lang::get!("flash.draft_shelved")
    } else {
        lang::get!("flash.draft_unshelved")
    };

    Ok(Redirect::back().with("status", status))
}

pub async fn shelve(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Redirect> {
    set_aside(user, id, true).await
}

pub async fn unshelve(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    set_aside(user, id, false).await
}

/// The kept points and branches of a draft.
pub async fn versions(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Page> {
    let Some(post) = posts::owned(user.id, &id)
        .await?
        .filter(|post| matches!(post.stage, PostStage::Draft | PostStage::Shelved))
    else {
        laravel::abort!(404);
    };
    let branches: Vec<drafts::Sibling> = drafts::family(&post).await?.iter().map(drafts::sibling).collect();

    Ok(inertia::render(
        "Posts/Versions",
        props! {
            "draft" => drafts::sibling(&post),
            "points" => drafts::points(&post).await?,
            "branches" => branches,
            "maxName" => drafts::MAX_NAME,
            "maxPurpose" => drafts::MAX_PURPOSE,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Point {
    #[validate(required, max_length(100))]
    name: String,
}

pub async fn store_point(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Point>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    match drafts::name_point(user.id, &id, &form.name).await? {
        Named::Done => Ok(Redirect::back().with("status", lang::get!("flash.point_saved"))),
        Named::Empty => Err(invalid("name", lang::get!("posts.point_empty"))),
        Named::NotFound => laravel::abort!(404),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Versioned {
    version: i64,
}

pub async fn restore_point(
    Authenticated(user): Authenticated<User>,
    Params((id, point)): Params<(String, u64)>,
    Valid(form): Valid<Versioned>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    match drafts::restore(user.id, &id, point, form.version).await? {
        Restored::Done(missing) => {
            let status = if missing == 0 {
                lang::get!("flash.point_restored")
            } else {
                lang::get!("flash.point_restored_without", count = missing)
            };
            Ok(Redirect::to(format!("/posts/{id}/edit")).with("status", status))
        }
        Restored::Stale => Err(invalid("version", lang::get!("posts.stale"))),
        Restored::NotFound => laravel::abort!(404),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Branch {
    #[validate(required, max_length(200))]
    purpose: String,
}

pub async fn fork(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Branch>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    match drafts::fork(user.id, &id, &form.purpose).await? {
        Forked::Done(branch) => {
            Ok(Redirect::to(format!("/posts/{branch}/edit")).with("status", lang::get!("flash.branch_made")))
        }
        Forked::TooMany => Err(invalid("purpose", lang::get!("posts.too_many_branches"))),
        Forked::NotFound => laravel::abort!(404),
    }
}

#[laravel::query]
pub struct With {
    with: Option<String>,
}

pub async fn compare(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Query(query): Query<With>,
) -> laravel::Result<Page> {
    let with = query.with.unwrap_or_default();
    let Some(comparison) = drafts::compare(user.id, &id, &with).await? else {
        laravel::abort!(404);
    };

    Ok(inertia::render("Posts/Compare", props! { "comparison" => comparison }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Merging {
    #[validate(required, max_length(32))]
    with: String,
    #[serde(default)]
    keys: Vec<String>,
    version: i64,
    with_version: i64,
}

pub async fn merge(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Merging>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if form.keys.is_empty() {
        return Err(invalid("keys", lang::get!("posts.nothing_chosen")));
    }
    if form.keys.len() > content::MAX_BLOCKS {
        return Err(content_error(content::ContentError::TooManyBlocks));
    }
    match drafts::take(user.id, &id, &form.with, &form.keys, form.version, form.with_version).await? {
        Taken::Done => Ok(Redirect::to(format!("/posts/{id}/edit")).with("status", lang::get!("flash.changes_taken"))),
        Taken::Stale => Err(invalid("keys", lang::get!("posts.stale"))),
        Taken::Content(error) => Err(content_error(error)),
        Taken::NotFound => laravel::abort!(404),
    }
}
