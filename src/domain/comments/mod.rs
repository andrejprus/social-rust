//! Replies under posts. Who may see a reply is decided here once, for the thread, its counts,
//! links to it, pictures, quotes and whatever the feed makes of them: the post must be
//! readable, a private branch is for the post author and its starter alone, and between two
//! people with a block neither is shown to the other. A reply written without a name is the
//! exception: blocking somebody and watching it vanish would tell who wrote it, so it stays,
//! and a reader may hide it by itself. A reply that may not be shown but has
//! replies under it stays as an empty place, without saying why.

pub mod controls;
pub mod counts;
pub mod curation;
pub mod follows;
mod notify;
pub mod promotion;
pub mod quote;
pub mod reads;
pub mod search;
pub mod thread;
pub mod tree;
pub mod write;

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use laravel::db::{Condition, col};

use crate::domain::login as sign_in;
use crate::domain::posts::{self, audience, expiry};
use crate::domain::privacy::{self, policy};
use crate::domain::{accounts, blocking};
use crate::models::{Audience, Comment, EVERY_READER, Post, PostStage, User};

/// The longest reply, in characters.
pub const MAX_BODY: usize = 4000;
/// People named besides the one answered.
pub const MAX_HANDLES: usize = 10;

/// Why no reply is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// The post is not out, or its time is over.
    Post,
    /// Its author chose who may comment, and the reader is not among them.
    Audience,
    /// Replies open later.
    NotYet,
    /// The time its author gave the replies is over.
    Ended,
    /// Only those the post names may reply, and the reader is not one of them.
    Mentioned,
    /// The reader has not confirmed their email address.
    Unconfirmed,
    /// The reader has not finished the questionnaire.
    Questionnaire,
}

impl Closed {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Post => "post",
            Self::Audience => "audience",
            Self::NotYet => "not_yet",
            Self::Ended => "ended",
            Self::Mentioned => "mentioned",
            Self::Unconfirmed => "unconfirmed",
            Self::Questionnaire => "questionnaire",
        }
    }
}

/// One reader at one post's replies, asked anew for every request.
#[derive(Debug)]
pub struct Access {
    pub viewer: u64,
    pub post: Post,
    /// Those with a block between them and the reader, in either direction.
    pub blocked: HashSet<u64>,
}

pub(crate) async fn blocked_with(viewer: u64) -> laravel::Result<HashSet<u64>> {
    let (mine, theirs) = blocking::hidden_from(viewer);

    Ok(User::query()
        .filter(col("users.id").is_in(mine) | col("users.id").is_in(theirs))
        .get()
        .await?
        .iter()
        .map(|user| user.id)
        .collect())
}

/// `None` unless the reader may read the post now.
pub async fn access_to(viewer: u64, post: Post) -> laravel::Result<Option<Access>> {
    let out = matches!(post.stage, PostStage::Published | PostStage::Archived);
    if !out || !audience::can_read(&post, Some(viewer)).await? {
        return Ok(None);
    }

    Ok(Some(Access {
        viewer,
        blocked: blocked_with(viewer).await?,
        post,
    }))
}

pub async fn access(viewer: u64, public_id: &str) -> laravel::Result<Option<Access>> {
    match posts::find(public_id).await? {
        Some(post) => access_to(viewer, post).await,
        None => Ok(None),
    }
}

impl Access {
    /// Whether a block keeps this reply of `author` from the reader. Never one without a name.
    pub fn apart(&self, comment: &Comment, author: u64) -> bool {
        !comment.anonymous && self.blocked.contains(&author)
    }

    /// The rows of `comments` under this post that are the reader's to know of.
    pub fn private_rule(&self) -> Condition {
        private_rule(self.viewer, self.post.author_id)
    }

    /// Every reply of the post the reader is to know of, the oldest first.
    pub async fn rows(&self) -> laravel::Result<Vec<Comment>> {
        Ok(Comment::query()
            .filter(Comment::post_id.eq(self.post.id))
            .filter(self.private_rule())
            .order_by(Comment::id)
            .get()
            .await?
            .into_iter()
            .collect())
    }

    /// The same as a tree takes them, with who may be shown.
    pub async fn tree_rows(&self, rows: &[Comment]) -> laravel::Result<Vec<tree::Row>> {
        let authors: Vec<u64> = rows.iter().filter_map(|row| row.author_id).collect();
        let visible: HashSet<u64> = User::query()
            .filter(User::id.is_in(authors))
            .filter(accounts::visible())
            .get()
            .await?
            .iter()
            .map(|user| user.id)
            .collect();

        Ok(rows
            .iter()
            .map(|row| tree::Row {
                id: row.id,
                parent: row.parent_id,
                author: row.author_id,
                shown: row.deleted_at.is_none()
                    && row
                        .author_id
                        .is_some_and(|author| visible.contains(&author) && !self.apart(row, author)),
                at: row.created_at,
            })
            .collect())
    }

    /// The reply with this number, if the reader is shown its words.
    pub async fn shown(&self, id: u64) -> laravel::Result<Option<Comment>> {
        let found = Comment::query()
            .filter(Comment::id.eq(id) & Comment::post_id.eq(self.post.id))
            .filter(self.private_rule())
            .first()
            .await?;
        let Some(comment) = found.filter(|comment| comment.deleted_at.is_none()) else {
            return Ok(None);
        };
        let Some(author) = comment.author_id.filter(|author| !self.apart(&comment, *author)) else {
            return Ok(None);
        };
        let open = User::find(author)
            .await?
            .is_some_and(|user| accounts::is_visible(&user));

        Ok(open.then_some(comment))
    }

    /// Whether the reader may reply now, in the branch starting at `root` or to the post
    /// itself: the right to read and to comment, on a post that is out, within the times
    /// and the circle its author set. The author is bound by the times, not by the circle.
    pub async fn closed(&self, root: Option<u64>) -> laravel::Result<Option<Closed>> {
        if self.post.stage != PostStage::Published || expiry::ended(&self.post) {
            return Ok(Some(Closed::Post));
        }
        if let Some(reader) = User::find(self.viewer).await? {
            match sign_in::unfinished(&reader).await? {
                Some(sign_in::Unfinished::Email) => return Ok(Some(Closed::Unconfirmed)),
                Some(sign_in::Unfinished::Questionnaire) => return Ok(Some(Closed::Questionnaire)),
                None => {}
            }
        }
        let own = self.viewer == self.post.author_id;
        if !own {
            let view = audience::rule(&self.post).await?;
            let mut comment = view.clone();
            comment.audience = Audience::parse(&self.post.comment_audience);
            let relation = privacy::relation(self.post.author_id, Some(self.viewer)).await?;
            if !policy::may_comment(&view, &comment, &relation).allowed {
                return Ok(Some(Closed::Audience));
            }
        }
        let settings = controls::settings(self.post.id).await?;
        let now = laravel::now().timestamp();
        if settings.opens_at.is_some_and(|at| at > now) {
            return Ok(Some(Closed::NotYet));
        }
        let kept_open = root.is_some() && root == settings.open_root;
        if settings.closes_at.is_some_and(|at| at <= now) && !kept_open {
            return Ok(Some(Closed::Ended));
        }
        let outside =
            !own && settings.policy == controls::MENTIONED && !controls::named_in(self.post.id, self.viewer).await?;

        Ok(outside.then_some(Closed::Mentioned))
    }
}

pub(super) fn private_rule(viewer: u64, post_author: u64) -> Condition {
    if viewer == post_author {
        col("comments.id").is_not_null()
    } else {
        col("comments.visibility").eq(EVERY_READER) | col("comments.private_to_id").eq(viewer)
    }
}

/// The comment with this number and the reader's way to it, if they are shown it.
pub async fn find(viewer: u64, id: u64) -> laravel::Result<Option<(Access, Comment)>> {
    let Some(row) = Comment::find(id).await? else {
        return Ok(None);
    };
    let Some(post) = Post::find(row.post_id).await? else {
        return Ok(None);
    };
    let Some(access) = access_to(viewer, post).await? else {
        return Ok(None);
    };
    let found = access.shown(id).await?;

    Ok(found.map(|comment| (access, comment)))
}

/// A row the reader is to know of, whether or not its words are shown: a branch starts and
/// folds at empty places too.
pub async fn reach(viewer: u64, id: u64) -> laravel::Result<Option<(Access, Comment)>> {
    let Some(row) = Comment::find(id).await? else {
        return Ok(None);
    };
    if row.visibility != EVERY_READER && row.private_to_id != Some(viewer) {
        let author = Post::find(row.post_id).await?.map(|post| post.author_id);
        if author != Some(viewer) {
            return Ok(None);
        }
    }
    let Some(post) = Post::find(row.post_id).await? else {
        return Ok(None);
    };

    Ok(access_to(viewer, post).await?.map(|access| (access, row)))
}

/// The first words of a text, to say which one is meant.
pub(crate) fn excerpt(text: &str) -> String {
    const MOST_CHARS: usize = 80;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(MOST_CHARS) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

/// The handles written in a text with `@`, in order and without repeats.
pub fn handles_in(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for (_, name) in tokens(text) {
        let key = name.to_ascii_lowercase();
        if !found.contains(&key) {
            found.push(key);
        }
    }

    found
}

/// Where each `@name` of a text stands, with the name. An address of email is none.
fn tokens(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut before = None;
    for (at, character) in text.char_indices() {
        if character == '@' && !before.is_some_and(|c: char| c.is_alphanumeric() || c == '_') {
            let rest = &text[at + 1..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            if end > 0 {
                found.push((at, &rest[..end]));
            }
        }
        before = Some(character);
    }

    found
}

/// The text with the names of `hidden` handles taken out.
pub fn without_handles(text: &str, hidden: &HashSet<String>, stand_in: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (at, name) in tokens(text) {
        if hidden.contains(&name.to_ascii_lowercase()) {
            out.push_str(&text[from..at]);
            out.push_str(stand_in);
            from = at + 1 + name.len();
        }
    }
    out.push_str(&text[from..]);

    out
}

/// The words of `text` behind `wanted`, picked from it as it reads once the `hidden` names
/// are taken out. A pick that ends inside a name taken out covers all of that name.
pub(crate) fn unmasked(text: &str, hidden: &HashSet<String>, stand_in: &str, wanted: &str) -> Option<String> {
    let mut shown = String::with_capacity(text.len());
    // For each name taken out: where the stand-in is shown, and where the name is written.
    let mut swaps: Vec<(Range<usize>, Range<usize>)> = Vec::new();
    let mut from = 0;
    for (at, name) in tokens(text) {
        if !hidden.contains(&name.to_ascii_lowercase()) {
            continue;
        }
        shown.push_str(&text[from..at]);
        let begins = shown.len();
        shown.push_str(stand_in);
        from = at + 1 + name.len();
        swaps.push((begins..shown.len(), at..from));
    }
    shown.push_str(&text[from..]);
    let found = quote::range(&shown, wanted)?;
    let written = |place: usize, end: bool| {
        let mut moved = place;
        for (stood, name) in &swaps {
            if place >= stood.end {
                moved = name.end + (place - stood.end);
            } else if place > stood.start {
                return if end { name.end } else { name.start };
            }
        }
        moved
    };

    Some(text[written(found.start, false)..written(found.end, true)].to_owned())
}

/// The handles among `texts` that name somebody with a block between them and the reader.
pub(crate) async fn hidden_handles(access: &Access, texts: &[&str]) -> laravel::Result<HashSet<String>> {
    hidden_among(&access.blocked, texts).await
}

pub(crate) async fn hidden_among(blocked: &HashSet<u64>, texts: &[&str]) -> laravel::Result<HashSet<String>> {
    if blocked.is_empty() {
        return Ok(HashSet::new());
    }
    let named: HashSet<String> = texts.iter().flat_map(|text| handles_in(text)).collect();
    let profiles: HashMap<u64, String> = crate::models::Profile::query()
        .filter(crate::models::Profile::handle.is_in(named.into_iter().collect::<Vec<_>>()))
        .get()
        .await?
        .iter()
        .map(|profile| (profile.user_id, profile.handle.clone()))
        .collect();

    Ok(profiles
        .into_iter()
        .filter(|(user, _)| blocked.contains(user))
        .map(|(_, handle)| handle)
        .collect())
}
