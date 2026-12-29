//! Who may read one's own post: the screen of one post's audience, its preview while writing
//! and its temporary links. Somebody else's post answers as one that does not exist.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use serde_json::{Value, json};

use super::posts::{ChoiceInput, choice_error, invalid, widening_error};
use crate::domain::circles;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::friends::list as friend_list;
use crate::domain::posts::audience::{self, Changed, Choice};
use crate::domain::posts::share::{self, Linked};
use crate::domain::posts::{self, content, preview, revisions, view};
use crate::domain::privacy::policy;
use crate::models::{Audience, PostAudienceChange, PostStage, User};

/// Where a new link's token waits for the one page that shows it.
const TOKEN: &str = "share_token";

/// The choice being looked at, in the address while writing.
#[laravel::query]
pub struct Looking {
    audience: Option<String>,
    comment: Option<String>,
    #[serde(default)]
    include_people: Vec<u64>,
    #[serde(default)]
    exclude_people: Vec<u64>,
    #[serde(default)]
    include_circles: Vec<u64>,
    #[serde(default)]
    exclude_circles: Vec<u64>,
    #[serde(default)]
    media: Vec<u64>,
    viewer: Option<u64>,
    /// The draft or post being looked at, whose named people stay acceptable.
    post: Option<String>,
    #[serde(default)]
    keep_members: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    choice: ChoiceInput,
    version: Option<i64>,
    #[serde(default)]
    confirm_widening: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewLink {
    days: i64,
}

async fn limited(user: u64) -> laravel::Result<bool> {
    Ok(policy::settings(user)
        .await?
        .is_some_and(|settings| settings.limited_mode))
}

/// What the preview of a choice says, for the composer. Nothing is stored.
pub async fn preview(
    Authenticated(user): Authenticated<User>,
    Query(looking): Query<Looking>,
) -> laravel::Result<Json<Value>> {
    let mut choice = Choice {
        audience: looking
            .audience
            .as_deref()
            .and_then(Audience::parse)
            .unwrap_or(Audience::OnlyMe),
        comment: looking
            .comment
            .as_deref()
            .and_then(Audience::parse)
            .unwrap_or(Audience::OnlyMe),
        include_people: looking.include_people,
        exclude_people: looking.exclude_people,
        include_circles: looking.include_circles,
        exclude_circles: looking.exclude_circles,
        ..Choice::default()
    }
    .tidied();
    let kept = match &looking.post {
        Some(id) => match posts::owned(user.id, id).await? {
            Some(post) => audience::stored(&post).await?,
            None => laravel::abort!(404),
        },
        None => audience::cached_default_choice(user.id).await?,
    };
    // Looked at exactly as publishing would store it, so that the two agree.
    if looking.keep_members
        && let Some(error) = audience::keep_today(user.id, &mut choice, &kept).await?
    {
        return Err(choice_error(error));
    }
    if let Some(error) = audience::check(user.id, &choice, &kept).await? {
        return Err(choice_error(error));
    }
    let (allowed, reason) = preview::guest(&choice, limited(user.id).await?);
    let preview = preview::preview(user.id, &choice, &looking.media, looking.viewer).await?;

    Ok(Json(json!({
        "preview": preview,
        "guest": { "allowed": allowed, "reason": reason },
    })))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(id): Params<String>,
    Query(looking): Query<Looking>,
) -> laravel::Result<Page> {
    let Some(post) = posts::owned(user.id, &id).await? else {
        laravel::abort!(404);
    };
    let Some(view) = view::view(&post, Some(user.id), None).await? else {
        laravel::abort!(404);
    };
    let choice = audience::stored(&post).await?;
    let media = content::media_of(&revisions::blocks_of(&post).await?);
    let (allowed, reason) = preview::guest(&choice, limited(user.id).await?);
    let preview = preview::preview(user.id, &choice, &media, looking.viewer).await?;
    // Only for somebody the author already knows: the same guard as the preview's own.
    let viewer_post = match looking.viewer.filter(|_| preview.person.is_some()) {
        Some(viewer) => view::preview_for(&post, viewer).await?,
        None => None,
    };
    let changes: Vec<Value> = PostAudienceChange::query()
        .filter(PostAudienceChange::post_id.eq(post.id))
        .order_by(PostAudienceChange::id.desc())
        .limit(20)
        .get()
        .await?
        .iter()
        .map(|change| {
            let audience = |stored: &str| {
                serde_json::from_str::<Choice>(stored)
                    .map(|choice| choice.audience)
                    .ok()
            };
            json!({
                "id": change.id,
                "from": audience(&change.previous),
                "to": audience(&change.current),
                "at": change.created_at,
            })
        })
        .collect();

    Ok(inertia::render(
        "Posts/Audience",
        props! {
            "post" => view,
            "version" => post.version,
            "published" => post.stage == PostStage::Published,
            "choice" => choice.clone(),
            "preview" => preview,
            "viewer" => looking.viewer,
            "guestPost" => view::view(&post, None, None).await?,
            "viewerPost" => viewer_post,
            "guest" => json!({ "allowed": allowed, "reason": reason }),
            "links" => share::links(post.id).await?,
            "lifetimes" => share::LIFETIMES,
            "token" => session.get::<String>(TOKEN),
            "changes" => changes,
            "circles" => circles::choices(user.id).await?,
            "friends" => friend_list::choices(user.id).await?,
            "named" => audience::named_people(user.id, &[&choice]).await?,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    Valid(form): Valid<Change>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    // A deleted post has no readers to choose.
    if posts::owned(user.id, &id).await?.is_none() {
        laravel::abort!(404);
    }
    let mut choice = form.choice.choice()?.tidied();
    if form.choice.keeps_members() {
        let Some(post) = posts::owned(user.id, &id).await? else {
            laravel::abort!(404);
        };
        let kept = audience::stored(&post).await?;
        if let Some(error) = audience::keep_today(user.id, &mut choice, &kept).await? {
            return Err(choice_error(error));
        }
    }

    match audience::change(user.id, &id, choice, form.confirm_widening, form.version).await? {
        Changed::Done => Ok(Redirect::back().with("status", lang::get!("flash.audience_saved"))),
        Changed::NotFound => laravel::abort!(404),
        Changed::Widens(reach) => Err(widening_error(reach)),
        Changed::Refused(error) => Err(choice_error(error)),
        Changed::Stale => Err(invalid("version", lang::get!("posts.stale"))),
    }
}

pub async fn store_link(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(id): Params<String>,
    Valid(form): Valid<NewLink>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;

    match share::create_link(user.id, &id, form.days).await? {
        Linked::Done(token) => {
            session.flash(TOKEN, token);
            Ok(Redirect::back().with("status", lang::get!("flash.link_made")))
        }
        Linked::NotFound => laravel::abort!(404),
        Linked::NotAllowed => Err(invalid("days", lang::get!("posts.link_not_allowed"))),
        Linked::TooMany => Err(invalid("days", lang::get!("posts.too_many_links"))),
    }
}

pub async fn destroy_link(
    Authenticated(user): Authenticated<User>,
    Params((id, link)): Params<(String, u64)>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    if !share::revoke(user.id, &id, link).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.link_ended")))
}
