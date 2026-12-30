//! People who sign a post with its author. A co-author is a friend who was asked, reads the
//! unpublished post to judge it, and whose approval of exactly that text the publication waits
//! for. Nothing here lets anybody else read it.

use laravel::db::{self, col};
use laravel::model::{create, update};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::audience;
use super::content::{self, Block};
use super::{cards, list, owned, revisions};
use crate::config::posts::PostsConfig;
use crate::domain::friends::{self, PersonSummary};
use crate::domain::notifications::{self, About, Event, Kind};
use crate::domain::privacy::profile::may_see_card;
use crate::domain::{accounts, blocking};
use crate::events::PostSignersChanged;
use crate::models::{CoauthorStatus, Post, PostCoauthor, PostStage, User};

/// What an approval covers: the words, pictures, readers and the link card. Moving the time
/// changes none of them.
pub(crate) async fn mark(post: u64, blocks: &[Block], choice: &audience::Choice) -> laravel::Result<String> {
    let mut blocks = content::normalize(blocks.to_vec());
    content::merge_duplicates(&mut blocks);
    let seen = serde_json::to_string(&(blocks, choice.clone().tidied(), cards::signed(post).await?))?;

    Ok(audience::hex(&Sha256::digest(seen.as_bytes())))
}

async fn stored_mark(post: &Post) -> laravel::Result<String> {
    mark(
        post.id,
        &revisions::blocks_of(post).await?,
        &audience::stored(post).await?,
    )
    .await
}

async fn rows(post: u64) -> laravel::Result<Vec<PostCoauthor>> {
    Ok(PostCoauthor::query()
        .filter(PostCoauthor::post_id.eq(post))
        .order_by(PostCoauthor::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Whether somebody asked has not approved the post as `mark` describes it.
pub(crate) async fn pending(post: u64, mark: &str) -> laravel::Result<bool> {
    Ok(rows(post)
        .await?
        .iter()
        .any(|row| row.status != CoauthorStatus::Approved || row.approved_mark.as_deref() != Some(mark)))
}

/// The same for the post as it is stored.
pub(crate) async fn waiting(post: &Post) -> laravel::Result<bool> {
    pending(post.id, &stored_mark(post).await?).await
}

fn unpublished(stage: PostStage) -> bool {
    matches!(stage, PostStage::Draft | PostStage::Shelved | PostStage::Scheduled)
}

/// Whether `viewer` may look at a post that is not out yet: somebody asked to sign it, who
/// has not said no, with no block between the two.
pub async fn can_preview(post: &Post, viewer: Option<u64>) -> laravel::Result<bool> {
    let Some(viewer) = viewer else {
        return Ok(false);
    };
    if !unpublished(post.stage) {
        return Ok(false);
    }
    let asked = PostCoauthor::query()
        .filter(PostCoauthor::post_id.eq(post.id))
        .filter(PostCoauthor::user_id.eq(viewer))
        .filter(col("post_coauthors.status").ne("declined"))
        .exists()
        .await?;
    // Only friends are asked, and only while they stay friends do they read it.
    if !asked || blocked(post.author_id, viewer).await? || !friends::are_friends(post.author_id, viewer).await? {
        return Ok(false);
    }

    Ok(User::find(post.author_id)
        .await?
        .is_some_and(|author| accounts::is_visible(&author)))
}

/// Takes back what either of the two asked the other to sign and was not out yet: without the
/// friendship the invitation would only hold the post up.
pub(crate) async fn on_friendship_ended(one: u64, other: u64) -> laravel::Result<()> {
    for (author, person) in [(one, other), (other, one)] {
        PostCoauthor::query()
            .filter(PostCoauthor::user_id.eq(person))
            .filter(
                col("post_coauthors.post_id").is_in(
                    db::table("posts")
                        .select(["id"])
                        .filter(col("posts.author_id").eq(author) & col("posts.published_at").is_null()),
                ),
            )
            .delete()
            .await?;
    }

    Ok(())
}

/// A published post that changed is no longer what was approved: the names come off until
/// each co-author approves it again.
pub(crate) async fn reopen(post: u64) -> laravel::Result<()> {
    for mut row in rows(post).await? {
        if row.status == CoauthorStatus::Approved {
            update!(row {
                status: CoauthorStatus::Invited,
                approved_mark: None::<String>,
            })
            .await?;
        }
    }

    Ok(())
}

/// Whether a block stands between the two, either way.
async fn blocked(author: u64, other: u64) -> laravel::Result<bool> {
    let (mine, theirs) = blocking::hidden_from(author);

    User::query()
        .filter(User::id.eq(other))
        .filter(col("users.id").is_in(mine) | col("users.id").is_in(theirs))
        .exists()
        .await
}

#[derive(Debug, PartialEq, Eq)]
pub enum Invited {
    Done,
    NotFound,
    /// Not a friend: answers as an account that does not exist.
    UnknownPerson,
    TooMany,
    /// Co-authors are asked before a post goes out.
    Published,
}

pub async fn invite(author: u64, public_id: &str, person: u64) -> laravel::Result<Invited> {
    db::transaction(async |_| {
        let Some(post) = owned(author, public_id).await? else {
            return Ok(Invited::NotFound);
        };
        if !unpublished(post.stage) {
            return Ok(Invited::Published);
        }
        if person == author || !friends::are_friends(author, person).await? || blocked(author, person).await? {
            return Ok(Invited::UnknownPerson);
        }
        let asked = rows(post.id).await?;
        if asked.iter().any(|row| row.user_id == person) {
            return Ok(Invited::Done);
        }
        if asked.len() as u64 >= laravel::config().section::<PostsConfig>().max_coauthors {
            return Ok(Invited::TooMany);
        }
        let asked = create!(PostCoauthor {
            post_id: post.id,
            user_id: person,
            status: CoauthorStatus::Invited,
        })
        .await?;
        let key = format!("coauthor_invite:{}", asked.id);
        let event = Event::new(person, Kind::CoauthorInvite, key, About::Post(post.id))
            .by(author)
            .on_post(post.id);
        notifications::record(event).await?;

        Ok(Invited::Done)
    })
    .await
}

/// The friends who can be asked.
pub async fn candidates(author: u64) -> laravel::Result<Vec<PersonSummary>> {
    let (mine, theirs) = blocking::hidden_from(author);
    let friends = User::query()
        .filter(friends::ids_condition("users.id", author))
        .filter(!col("users.id").is_in(mine))
        .filter(!col("users.id").is_in(theirs))
        .order_by(User::name)
        .limit(200)
        .get()
        .await?;
    let ids: Vec<u64> = friends.iter().map(|user| user.id).collect();

    friends::summaries(author, &ids).await
}

/// Those who lately signed or were asked to sign the author's posts, the latest first.
pub(crate) async fn recent(author: u64) -> laravel::Result<Vec<u64>> {
    let asked = PostCoauthor::query()
        .filter(
            col("post_coauthors.post_id").is_in(
                db::table("posts")
                    .select(["id"])
                    .filter(col("posts.author_id").eq(author)),
            ),
        )
        .order_by(PostCoauthor::id.desc())
        .limit(20)
        .get()
        .await?;
    let mut found = Vec::new();
    for row in asked.iter() {
        if !found.contains(&row.user_id) {
            found.push(row.user_id);
        }
    }

    Ok(found)
}

/// Whoever shows a published post takes the names under it anew.
async fn signed_again(post: &Post) -> laravel::Result<()> {
    if post.stage == PostStage::Published {
        PostSignersChanged { post_id: post.id }.dispatch().await?;
    }

    Ok(())
}

/// Takes a co-author off: the author any of them, a co-author only themselves. `false` if
/// there is nothing of the kind.
pub async fn remove(actor: u64, public_id: &str, person: u64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(post) = super::find(public_id).await? else {
            return Ok(false);
        };
        if actor != post.author_id && actor != person {
            return Ok(false);
        }
        let Some(row) =
            PostCoauthor::first_where(PostCoauthor::post_id.eq(post.id) & PostCoauthor::user_id.eq(person)).await?
        else {
            return Ok(false);
        };
        row.delete().await?;
        signed_again(&post).await?;

        Ok(true)
    })
    .await
}

#[derive(Debug, PartialEq, Eq)]
pub enum Answered {
    Done,
    NotFound,
    /// Changed since the co-author looked at it.
    Changed,
}

/// What the page a co-author answers from showed.
pub async fn current_mark(post: &Post) -> laravel::Result<String> {
    stored_mark(post).await
}

/// A co-author's approval of the post as they read it (`version` and `mark`), or their refusal.
pub async fn answer(
    person: u64,
    public_id: &str,
    version: i64,
    mark: &str,
    approve: bool,
) -> laravel::Result<Answered> {
    db::transaction(async |_| {
        let Some(post) = super::find(public_id).await? else {
            return Ok(Answered::NotFound);
        };
        let row =
            PostCoauthor::first_where(PostCoauthor::post_id.eq(post.id) & PostCoauthor::user_id.eq(person)).await?;
        let Some(mut row) = row else {
            return Ok(Answered::NotFound);
        };
        // A published post is answered again only where a change reopened the question.
        let open = if unpublished(post.stage) {
            friends::are_friends(post.author_id, person).await?
        } else {
            post.stage == PostStage::Published
                && row.status == CoauthorStatus::Invited
                && audience::can_read(&post, Some(person)).await?
        };
        if !open || blocked(post.author_id, person).await? {
            return Ok(Answered::NotFound);
        }
        if approve {
            let current = stored_mark(&post).await?;
            if post.version != version || current != mark {
                return Ok(Answered::Changed);
            }
            update!(row {
                status: CoauthorStatus::Approved,
                approved_mark: Some(current),
            })
            .await?;
        } else {
            update!(row {
                status: CoauthorStatus::Declined,
                approved_mark: None::<String>,
            })
            .await?;
        }
        signed_again(&post).await?;

        Ok(Answered::Done)
    })
    .await
}

/// The ids of those who signed or were asked to.
pub(crate) async fn ids(post: u64) -> laravel::Result<Vec<u64>> {
    Ok(rows(post).await?.iter().map(|row| row.user_id).collect())
}

/// One co-author as the post's author and the co-authors see them.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signer {
    pub person: PersonSummary,
    /// `invited`, `approved`, `outdated` or `declined`.
    pub state: &'static str,
}

pub async fn signers(post: &Post, viewer: u64) -> laravel::Result<Vec<Signer>> {
    let asked = rows(post.id).await?;
    if asked.is_empty() {
        return Ok(Vec::new());
    }
    let current = stored_mark(post).await?;
    let mut ids = Vec::new();
    for row in &asked {
        // Co-authors who blocked one another are not told of each other.
        if row.user_id == viewer || !blocked(viewer, row.user_id).await? {
            ids.push(row.user_id);
        }
    }
    let people = friends::summaries(viewer, &ids).await?;

    Ok(asked
        .iter()
        .filter_map(|row| {
            let person = people.iter().find(|person| person.id == row.user_id)?.clone();
            let state = match row.status {
                CoauthorStatus::Invited => "invited",
                CoauthorStatus::Declined => "declined",
                // Once out, what was approved is history.
                CoauthorStatus::Approved
                    if !unpublished(post.stage) || row.approved_mark.as_deref() == Some(current.as_str()) =>
                {
                    "approved"
                }
                CoauthorStatus::Approved => "outdated",
            };
            Some(Signer { person, state })
        })
        .collect())
}

/// The co-authors named under a post, as far as `viewer` may see each of them.
pub async fn credited(post: &Post, viewer: Option<u64>) -> laravel::Result<Vec<PersonSummary>> {
    let approved = PostCoauthor::query()
        .filter(PostCoauthor::post_id.eq(post.id))
        .filter(col("post_coauthors.status").eq("approved"))
        .order_by(PostCoauthor::id)
        .get()
        .await?;
    let mut found = Vec::new();
    for row in approved.into_iter() {
        let Some(user) = User::find(row.user_id).await? else {
            continue;
        };
        if blocked(post.author_id, user.id).await? || !may_see_card(&user, viewer).await? {
            continue;
        }
        let Some(profile) = crate::domain::profiles::find(user.id).await? else {
            continue;
        };
        found.push(PersonSummary {
            id: user.id,
            avatar_url: user
                .avatar
                .as_ref()
                .map(|path| format!("{}/{path}", crate::models::AVATAR_PATH)),
            name: user.name,
            handle: profile.handle,
        });
    }

    Ok(found)
}

/// A post somebody else wrote and asked this person to sign.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shared {
    pub id: String,
    pub excerpt: String,
    pub author: PersonSummary,
    pub stage: PostStage,
    pub version: i64,
    pub state: &'static str,
}

pub async fn shared_with(person: u64) -> laravel::Result<Vec<Shared>> {
    let asked = PostCoauthor::query()
        .filter(PostCoauthor::user_id.eq(person))
        .order_by(PostCoauthor::id.desc())
        .limit(100)
        .get()
        .await?;
    let mut found = Vec::new();
    for row in asked.into_iter() {
        let Some(post) = Post::find(row.post_id).await? else {
            continue;
        };
        let readable = match post.stage {
            PostStage::Published => audience::can_read(&post, Some(person)).await?,
            _ => can_preview(&post, Some(person)).await?,
        };
        if !readable {
            continue;
        }
        let Some(author) = friends::summaries(person, &[post.author_id]).await?.pop() else {
            continue;
        };
        let state = match row.status {
            CoauthorStatus::Invited => "invited",
            CoauthorStatus::Declined => "declined",
            CoauthorStatus::Approved
                if post.stage == PostStage::Published
                    || row.approved_mark.as_deref() == Some(stored_mark(&post).await?.as_str()) =>
            {
                "approved"
            }
            CoauthorStatus::Approved => "outdated",
        };
        found.push(Shared {
            id: post.public_id.clone(),
            excerpt: list::excerpt(&super::mentions::words(&post, person).await?),
            author,
            stage: post.stage,
            version: post.version,
            state,
        });
    }

    Ok(found)
}
