//! Posting, changing and taking back a reply.

use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::lang;
use laravel::model::{create, update};
use laravel::storage;
use laravel::time::Timestamp;

use super::notify;
use super::{Access, Closed, MAX_BODY, MAX_HANDLES, curation, find, handles_in, hidden_handles, quote, unmasked};
use crate::domain::feed::sync;
use crate::domain::notifications::{self, About};
use crate::domain::posts::{audience, mentions};
use crate::domain::privacy::policy;
use crate::domain::{handles, media, reactions};
use crate::models::{
    Comment, CommentAddressee, EVERY_READER, MEDIA_DISK, MENTION, POST_AUTHOR_ONLY, Post, REPLY_TO, User,
};

/// The longest text that describes a picture or a correction.
pub const MAX_NOTE: usize = 200;

/// Lines picked to answer. Only what names them; the words come from the source.
#[derive(Clone, Debug)]
pub struct Picked {
    /// A reply, or nothing for the post.
    pub source: Option<u64>,
    pub text: String,
    /// Only the first sentence of them.
    pub short: bool,
}

#[derive(Debug, Default)]
pub struct Draft {
    pub client_token: String,
    pub body: String,
    pub parent: Option<u64>,
    /// Only the post author is to read it.
    pub private: bool,
    pub anonymous: bool,
    /// Asks something; for a reply to the post itself.
    pub question: bool,
    /// People named besides those in the text.
    pub handles: Vec<String>,
    pub quote: Option<Picked>,
    pub image: Option<Vec<u8>>,
    pub image_alt: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Empty,
    TooLong(usize),
    Closed(Closed),
    /// The reply answered is no longer shown.
    Parent,
    /// The words picked are not there to be quoted.
    Quote,
    /// Not a picture that can be kept.
    Image,
    /// The same submission was taken already, with other words.
    Repeated,
    /// Somebody changed the reply in the meantime.
    Stale,
}

fn now() -> Timestamp {
    laravel::now().timestamp()
}

/// A form sends a line break as two characters where the writer's counter saw one.
fn unix_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn length(text: &str) -> Result<(), Refused> {
    let length = text.chars().count();
    if length > MAX_BODY {
        return Err(Refused::TooLong(length - MAX_BODY));
    }

    Ok(())
}

/// Those a reply may name: they can read it, and they allow its writer to name them. Anybody
/// else is left out without a word, so that nobody learns who keeps them apart.
async fn named(access: &Access, handles: &[String], private_to: Option<Option<u64>>) -> laravel::Result<Vec<u64>> {
    let mut found = Vec::new();
    for handle in handles {
        if found.len() == MAX_HANDLES {
            break;
        }
        let Some(profile) = handles::find_current(handle.trim_start_matches('@')).await? else {
            continue;
        };
        let id = profile.user_id;
        let kept_apart = access.blocked.contains(&id);
        let outside = private_to.is_some_and(|to| id != access.post.author_id && to != Some(id));
        if id == access.viewer || kept_apart || outside || found.contains(&id) {
            continue;
        }
        let Some(user) = User::find(id).await? else {
            continue;
        };
        if audience::can_read(&access.post, Some(id)).await? && policy::may_mention(access.viewer, &user).await? {
            found.push(id);
        }
    }

    Ok(found)
}

async fn address(comment: u64, user: u64, kind: &str) -> laravel::Result<()> {
    CommentAddressee::first_or_create(
        CommentAddressee::comment_id.eq(comment) & CommentAddressee::user_id.eq(user),
        create!(CommentAddressee {
            comment_id: comment,
            user_id: user,
            kind: kind.to_owned(),
        }),
    )
    .await?;

    Ok(())
}

/// The reply a repeated submission already stored, or why it cannot be one.
async fn earlier(access: &Access, draft: &Draft, body: &str) -> laravel::Result<Option<Result<u64, Refused>>> {
    let found = Comment::query()
        .filter(Comment::author_id.eq(access.viewer))
        .filter(Comment::client_token.eq(draft.client_token.as_str()))
        .first()
        .await?;

    Ok(found.map(|row| {
        let same = row.post_id == access.post.id && row.parent_id == draft.parent && row.body == body;
        if same { Ok(row.id) } else { Err(Refused::Repeated) }
    }))
}

/// Stores a reply and returns its number. Sending the same one again returns the same number.
pub async fn create(access: &Access, draft: Draft) -> laravel::Result<Result<u64, Refused>> {
    let body = unix_lines(draft.body.trim());
    if let Some(known) = earlier(access, &draft, &body).await? {
        return Ok(known);
    }
    let parent = match draft.parent {
        Some(id) => match access.shown(id).await? {
            Some(parent) => Some(parent),
            None => return Ok(Err(Refused::Parent)),
        },
        None => None,
    };
    if let Some(closed) = access.closed(parent.as_ref().and_then(|parent| parent.root_id)).await? {
        return Ok(Err(Refused::Closed(closed)));
    }
    if body.is_empty() && draft.image.is_none() {
        return Ok(Err(Refused::Empty));
    }
    if let Err(refused) = length(&body) {
        return Ok(Err(refused));
    }
    // A private branch stays private; the post author opens none with themselves.
    let (visibility, private_to) = match &parent {
        Some(parent) if parent.visibility == POST_AUTHOR_ONLY => (POST_AUTHOR_ONLY, parent.private_to_id),
        _ if draft.private && access.viewer != access.post.author_id => (POST_AUTHOR_ONLY, Some(access.viewer)),
        _ => (EVERY_READER, None),
    };
    let quoted = match &draft.quote {
        Some(picked) => {
            let wanted = unix_lines(&picked.text);
            let taken = match picked.source {
                // Words read by fewer are not carried to more.
                Some(id) => match access.shown(id).await? {
                    Some(source) if source.visibility == EVERY_READER || visibility == POST_AUTHOR_ONLY => {
                        // Picked from what the writer was shown, kept as the source has it.
                        let hidden = hidden_handles(access, &[source.body.as_str()]).await?;
                        let someone = lang::get!("posts.mention_someone");
                        unmasked(&source.body, &hidden, &someone, &wanted)
                            .and_then(|words| quote::take(&source.body, &words, picked.short))
                    }
                    _ => None,
                },
                None => {
                    let words = mentions::words(&access.post, access.viewer).await?;
                    quote::take(&words, &wanted, picked.short)
                }
            };
            match taken {
                Some(text) => Some((picked.source.and_then(|id| i64::try_from(id).ok()), text)),
                None => return Ok(Err(Refused::Quote)),
            }
        }
        None => None,
    };
    let private = (visibility == POST_AUTHOR_ONLY).then_some(private_to);
    let mut wanted = draft.handles.clone();
    wanted.extend(handles_in(&body));
    let mentioned = named(access, &wanted, private).await?;
    let picture = match &draft.image {
        Some(bytes) => {
            let Some(encoded) = media::reencode(bytes) else {
                return Ok(Err(Refused::Image));
            };
            let path = format!("comments/{}.{}", laravel::str::random(24), encoded.extension);
            storage::disk(MEDIA_DISK)?.put(&path, encoded.bytes).await?;
            Some((path, i64::from(encoded.width), i64::from(encoded.height)))
        }
        None => None,
    };
    let alt: String = draft.image_alt.trim().chars().take(MAX_NOTE).collect();

    let stored = db::transaction(async |_| {
        let mut comment = create!(Comment {
            post_id: access.post.id,
            parent_id: parent.as_ref().map(|parent| parent.id),
            root_id: parent.as_ref().and_then(|parent| parent.root_id),
            depth: parent.as_ref().map_or(0, |parent| parent.depth + 1),
            author_id: Some(access.viewer),
            client_token: draft.client_token.clone(),
            body: body.clone(),
            visibility: visibility.to_owned(),
            private_to_id: private_to,
            anonymous: draft.anonymous,
            is_question: draft.question && parent.is_none(),
            quote_source_id: quoted.as_ref().and_then(|(source, _)| *source),
            quote_text: quoted.as_ref().map(|(_, text)| text.clone()),
            image_path: picture.as_ref().map(|(path, _, _)| path.clone()),
            image_width: picture.as_ref().map(|(_, width, _)| *width),
            image_height: picture.as_ref().map(|(_, _, height)| *height),
            image_alt: picture.as_ref().filter(|_| !alt.is_empty()).map(|_| alt.clone()),
        })
        .await?;
        let id = comment.id;
        if parent.is_none() {
            update!(comment { root_id: Some(id) }).await?;
        }
        let answered = parent.as_ref().and_then(|parent| parent.author_id);
        if let Some(author) = answered.filter(|author| *author != access.viewer) {
            address(id, author, REPLY_TO).await?;
        }
        for user in &mentioned {
            address(id, *user, MENTION).await?;
        }
        notify::written(&access.post, &comment, access.viewer, answered, &mentioned).await?;
        sync::record(access.post.id, "counters").await?;

        Ok(id)
    })
    .await;

    match stored {
        Ok(id) => Ok(Ok(id)),
        Err(error) => {
            // A row that could not be written must not leave a file behind.
            if let Some((path, _, _)) = picture {
                media::delete_files([path]).await?;
            }
            // The same submission may have arrived twice at once.
            match earlier(access, &draft, &body).await? {
                Some(known) => Ok(known),
                None => Err(error),
            }
        }
    }
}

/// Changes the words of the writer's own reply. `version` is the one they were editing.
pub async fn edit(
    access: &Access,
    comment: Comment,
    body: &str,
    note: &str,
    version: i64,
) -> laravel::Result<Result<(), Refused>> {
    let body = unix_lines(body.trim());
    let note: String = note.trim().chars().take(MAX_NOTE).collect();
    let note = (!note.is_empty()).then_some(note);
    if body.is_empty() && comment.image_path.is_none() {
        return Ok(Err(Refused::Empty));
    }
    if let Err(refused) = length(&body) {
        return Ok(Err(refused));
    }
    // The same change sent twice is one change.
    if comment.body == body && comment.correction_note == note {
        return Ok(Ok(()));
    }
    // Whoever may no longer reply may no longer rewrite either; taking back stays open.
    if let Some(closed) = access.closed(comment.root_id).await? {
        return Ok(Err(Refused::Closed(closed)));
    }
    if comment.body_version != version {
        return Ok(Err(Refused::Stale));
    }
    let before = handles_in(&comment.body);
    let after = handles_in(&body);
    let private = (comment.visibility == POST_AUTHOR_ONLY).then_some(comment.private_to_id);
    let dropped: Vec<String> = before.iter().filter(|name| !after.contains(name)).cloned().collect();
    let added: Vec<String> = after.iter().filter(|name| !before.contains(name)).cloned().collect();
    let added = named(access, &added, private).await?;
    let mut gone = Vec::new();
    for handle in dropped {
        if let Some(profile) = handles::find_current(&handle).await? {
            gone.push(profile.user_id);
        }
    }

    db::transaction(async |_| {
        // Only the version that was edited is replaced, so of two changes at once one is told.
        let changed = Comment::query()
            .filter(Comment::id.eq(comment.id))
            .filter(Comment::body_version.eq(version))
            .filter(col("comments.deleted_at").is_null())
            .update()
            .body(body.clone())
            .body_version(version + 1)
            .edited_at(Some(now()))
            .correction_note(note.clone())
            .await?;
        if changed == 0 {
            return Ok(Err(Refused::Stale));
        }
        CommentAddressee::query()
            .filter(CommentAddressee::comment_id.eq(comment.id))
            .filter(col("comment_addressees.kind").eq(MENTION))
            .filter(CommentAddressee::user_id.is_in(gone.clone()))
            .delete()
            .await?;
        notify::named(&access.post, &comment, &body, access.viewer, &added).await?;
        for user in &added {
            address(comment.id, *user, MENTION).await?;
        }

        Ok(Ok(()))
    })
    .await
}

/// Empties a row for good and returns the picture it had. What quoted it loses the words too.
async fn empty(mut comment: Comment) -> laravel::Result<Option<String>> {
    let picture = comment.image_path.clone();
    update!(comment {
        body: String::new(),
        quote_source_id: None::<i64>,
        quote_text: None::<String>,
        image_path: None::<String>,
        image_width: None::<i64>,
        image_height: None::<i64>,
        image_alt: None::<String>,
        correction_note: None::<String>,
        deleted_at: Some(now()),
    })
    .await?;
    CommentAddressee::query()
        .filter(CommentAddressee::comment_id.eq(comment.id))
        .delete()
        .await?;
    reactions::forget(reactions::COMMENT, &[comment.id]).await?;
    curation::forget(&comment).await?;
    let number = i64::try_from(comment.id).unwrap_or_default();
    let quoting = Comment::query()
        .filter(col("comments.quote_source_id").eq(number))
        .get()
        .await?;
    for mut other in quoting.into_iter() {
        update!(other {
            quote_text: None::<String>
        })
        .await?;
    }

    Ok(picture)
}

/// Takes back the writer's own reply. Those under it stay. `None` for a reply that is not
/// theirs to know of, `Some(false)` for one that is somebody else's.
pub async fn delete(viewer: u64, id: u64) -> laravel::Result<Option<bool>> {
    let Some(row) = Comment::find(id).await? else {
        return Ok(None);
    };
    if row.author_id != Some(viewer) {
        return Ok(find(viewer, id).await?.map(|_| false));
    }
    // Their own words are theirs to take back even once the post is closed to them.
    if row.deleted_at.is_some() {
        return Ok(Some(true));
    }
    let post = row.post_id;
    let picture = db::transaction(async |_| {
        let picture = empty(row.clone()).await?;
        notifications::source_removed(About::Comment(row.id)).await?;
        sync::record(post, "counters").await?;

        Ok(picture)
    })
    .await?;
    media::delete_files(picture).await?;

    Ok(Some(true))
}

/// Takes the words of an account that is being removed, inside the same transaction. Returns
/// the files to delete once it has committed.
pub async fn retire_author(user: u64) -> laravel::Result<Vec<String>> {
    let mut files = Vec::new();
    let mut posts: HashMap<u64, ()> = HashMap::new();
    let rows = Comment::query().filter(Comment::author_id.eq(user)).get().await?;
    for row in rows.into_iter() {
        posts.insert(row.post_id, ());
        if row.deleted_at.is_none() {
            files.extend(empty(row).await?);
        }
    }
    for post in posts.into_keys() {
        sync::record(post, "counters").await?;
    }
    // Replies under their own posts go with the posts; their pictures are collected first.
    let own = Post::query().filter(Post::author_id.eq(user)).get().await?;
    for post in own.into_iter() {
        files.extend(pictures_under(post.id).await?);
        reactions::forget_post(post.id).await?;
    }

    Ok(files)
}

/// The pictures of every reply under a post, to delete once the post is gone.
pub async fn pictures_under(post: u64) -> laravel::Result<Vec<String>> {
    Ok(Comment::query()
        .filter(Comment::post_id.eq(post))
        .filter(col("comments.image_path").is_not_null())
        .get()
        .await?
        .iter()
        .filter_map(|row| row.image_path.clone())
        .collect())
}
