//! The end of a post: from then on only its author reads it, and readers who could read it may
//! be sent on to a newer post.

use laravel::db::{self, col};
use laravel::model::update;
use laravel::time::{Timestamp, ToSpan};

use super::audience;
use super::{life, owned};
use crate::config::posts::PostsConfig;
use crate::domain::accounts;
use crate::domain::notifications::{self, About, Event, Kind};
use crate::domain::privacy::{self, decide};
use crate::events::PostExpiring;
use crate::models::{Post, PostStage, User};

/// The most posts looked after in one run.
const BATCH: u64 = 200;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

pub fn ended(post: &Post) -> bool {
    post.expires_at.is_some_and(|at| at <= now())
}

/// Whether the author is to be told that the end is near.
pub fn ending_soon(post: &Post) -> bool {
    let hours = laravel::config().section::<PostsConfig>().expiry_warning_hours.max(0);

    post.expires_at
        .is_some_and(|at| at > now() && at <= now() + hours.hours())
}

/// The other posts of the author that this one may point readers to once it has ended.
pub async fn successors(post: &Post) -> laravel::Result<Vec<Post>> {
    Ok(Post::query()
        .filter(Post::author_id.eq(post.author_id))
        .filter(col("posts.stage").eq("published"))
        .filter(col("posts.id").ne(post.id))
        .order_by(Post::id.desc())
        .limit(50)
        .get()
        .await?
        .into_iter()
        .filter(|other| !ended(other))
        .collect())
}

/// The address of the post the author chose to point to.
pub async fn chosen(post: &Post) -> laravel::Result<Option<String>> {
    Ok(match post.replacement_post_id {
        Some(id) => Post::find(id).await?.map(|next| next.public_id),
        None => None,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Ending {
    Done,
    NotFound,
    Past,
    /// The end comes before the post goes out.
    BeforePublication,
    /// Not another published post of the author.
    Replacement,
}

/// Sets when a post ends and, if wished, which of one's own posts readers are sent on to.
pub async fn set(author: u64, public_id: &str, at: Timestamp, replacement: Option<&str>) -> laravel::Result<Ending> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await? else {
            return Ok(Ending::NotFound);
        };
        if post.stage == PostStage::Archived {
            return Ok(Ending::NotFound);
        }
        if at <= now() {
            return Ok(Ending::Past);
        }
        if post.scheduled_at.is_some_and(|out| at <= out) {
            return Ok(Ending::BeforePublication);
        }
        let replacement = match replacement.filter(|id| !id.is_empty()) {
            Some(id) => {
                let found = owned(author, id)
                    .await?
                    .filter(|other| other.stage == PostStage::Published && other.id != post.id);
                let Some(found) = found else {
                    return Ok(Ending::Replacement);
                };
                Some(found.id)
            }
            None => None,
        };
        update!(post {
            expires_at: Some(at),
            expiry_warned_at: None::<Timestamp>,
            expired_at: None::<Timestamp>,
            replacement_post_id: replacement,
        })
        .await?;

        Ok(Ending::Done)
    })
    .await
}

/// Lets the post stay. `false` if there is no such post of the author.
pub async fn cancel(author: u64, public_id: &str) -> laravel::Result<bool> {
    let Some(mut post) = owned(author, public_id).await? else {
        return Ok(false);
    };
    update!(post {
        expires_at: None::<Timestamp>,
        expires_with: None::<String>,
        expiry_warned_at: None::<Timestamp>,
        expired_at: None::<Timestamp>,
        replacement_post_id: None::<u64>,
    })
    .await?;

    Ok(true)
}

/// Ends every post tied to `reference` now, for the module that runs the thing it names.
pub async fn end_with(reference: &str) -> laravel::Result<u64> {
    let tied = Post::query()
        .filter(col("posts.expires_with").eq(reference))
        .filter(col("posts.expired_at").is_null())
        .limit(BATCH)
        .get()
        .await?;
    let mut ended = 0;
    for mut post in tied.into_iter() {
        update!(post {
            expires_at: Some(now())
        })
        .await?;
        ended += 1;
    }
    look_after().await?;

    Ok(ended)
}

/// Tells authors of ends that are near, once each, and closes what has ended.
pub async fn look_after() -> laravel::Result<()> {
    let hours = laravel::config().section::<PostsConfig>().expiry_warning_hours.max(0);
    let near = Post::query()
        .filter(col("posts.stage").eq("published"))
        .filter(col("posts.expires_at").gt(now()))
        .filter(col("posts.expires_at").le(now() + hours.hours()))
        .filter(col("posts.expiry_warned_at").is_null())
        .limit(BATCH)
        .get()
        .await?;
    for post in near.into_iter() {
        db::transaction(async |_| {
            let mut post = post.clone();
            update!(post {
                expiry_warned_at: Some(now())
            })
            .await?;
            if let Some(ends) = post.expires_at {
                let key = format!("post_expiring:{}:{}", post.id, ends.as_millisecond());
                let event = Event::new(post.author_id, Kind::PostExpiring, key, About::Post(post.id))
                    .on_post(post.id)
                    .until(ends);
                notifications::record(event).await?;
            }
            PostExpiring { post_id: post.id }.dispatch().await
        })
        .await?;
    }

    let over = Post::query()
        .filter(col("posts.stage").eq("published"))
        .filter(col("posts.expires_at").le(now()))
        .filter(col("posts.expired_at").is_null())
        .limit(BATCH)
        .get()
        .await?;
    for post in over.into_iter() {
        db::transaction(async |_| {
            let mut post = post.clone();
            update!(post {
                expired_at: Some(now()),
                pinned_at: None::<Timestamp>,
                pinned_until: None::<Timestamp>,
                pin_position: None::<i64>,
            })
            .await?;
            audience::revoke_links(post.id).await?;
            life::withdrawn(post.id).await
        })
        .await?;
    }

    Ok(())
}

/// The newer post an ended one points to, for a reader who could read the old one and can
/// read the new one. Everybody else learns nothing.
pub async fn replacement(post: &Post, viewer: Option<u64>) -> laravel::Result<Option<String>> {
    if post.stage != PostStage::Published || !ended(post) {
        return Ok(None);
    }
    let Some(next) = post.replacement_post_id else {
        return Ok(None);
    };
    let visible = User::find(post.author_id)
        .await?
        .is_some_and(|author| accounts::is_visible(&author));
    if !visible {
        return Ok(None);
    }
    let relation = privacy::relation(post.author_id, viewer).await?;
    if !decide(&audience::rule(post).await?, &relation).allowed {
        return Ok(None);
    }
    let Some(next) = Post::find(next).await? else {
        return Ok(None);
    };

    Ok(audience::can_read(&next, viewer).await?.then(|| next.public_id.clone()))
}
