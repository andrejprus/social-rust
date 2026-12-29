//! Replies found across the discussions a reader may open. One condition says what they are
//! shown, and every filter only narrows it, so no filter can bring anything else to light.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Condition, col};
use laravel::time::Timestamp;
use serde::Serialize;

use super::{blocked_with, follows, hidden_among, without_handles};
use crate::domain::accounts;
use crate::domain::posts::{audience, mentions};
use crate::domain::reactions::{self, prefs};
use crate::models::{Comment, CommentAddressee, EVERY_READER, MENTION, Post, Profile, Reaction, ThreadFollow, User};

pub const PER_PAGE: usize = 20;
/// Kinds of replies or branches to keep.
pub const ONLY: [&str; 6] = [
    "questions",
    "unanswered_by_author",
    "links",
    "mentions",
    "after_edit",
    "followed",
];
pub const REPLIES: [&str; 3] = ["mine", "to_me", "unanswered"];
pub const VISIBILITY: [&str; 2] = ["thread", "post_author"];

/// What is asked for. An empty or unknown word narrows nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    /// The public id of one post.
    pub post: String,
    /// The number of the first reply of one branch.
    pub root: String,
    /// The handle of one writer; their anonymous replies are not theirs to anybody.
    pub by: String,
    pub replies: String,
    pub visibility: String,
    pub only: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub id: u64,
    pub excerpt: String,
    /// Nothing for an anonymous reply.
    pub name: Option<String>,
    pub post: String,
    pub post_excerpt: String,
    pub post_author: String,
    pub created_at: Timestamp,
    pub private: bool,
    pub question: bool,
    pub solved: bool,
}

struct Reader {
    viewer: u64,
    blocked: HashSet<u64>,
}

impl Reader {
    fn posts() -> db::Builder {
        db::table("posts").select(["id"])
    }

    fn readable(&self) -> Condition {
        audience::readable_by(Some(self.viewer)) & col("posts.stage").is_in(["published", "archived"])
    }

    /// The replies whose words this reader is shown.
    fn shown(&self) -> Condition {
        let mine = Self::posts().filter(col("posts.author_id").eq(self.viewer));
        let written = db::table("users").select(["id"]).filter(accounts::visible());

        col("comments.post_id").is_in(Self::posts().filter(self.readable()))
            & col("comments.deleted_at").is_null()
            & col("comments.author_id").is_in(written)
            & (col("comments.author_id").is_not_in(self.blocked.iter().copied().collect::<Vec<_>>())
                | col("comments.anonymous").eq(true))
            & (col("comments.visibility").eq(EVERY_READER)
                | col("comments.private_to_id").eq(self.viewer)
                | col("comments.post_id").is_in(mine))
    }

    /// The replies that no reply shown to this reader answers, optionally only theirs.
    fn unanswered(&self, by: Option<u64>) -> Condition {
        let mut answers = db::table("comments")
            .select(["parent_id"])
            .filter(col("comments.parent_id").is_not_null() & self.shown());
        if let Some(writer) = by {
            answers = answers.filter(col("comments.author_id").eq(writer));
        }

        col("comments.id").is_not_in(answers)
    }

    /// The branches the author of their post has neither answered under their name nor
    /// reacted to where this reader may see that.
    async fn untouched_by_author(&self) -> laravel::Result<Condition> {
        let posts: HashMap<u64, u64> = Post::query()
            .filter(col("posts.id").is_in(db::table("comments").select(["post_id"])))
            .filter(self.readable())
            .get()
            .await?
            .iter()
            .map(|post| (post.id, post.author_id))
            .collect();
        let authors: Vec<u64> = posts.values().copied().collect::<HashSet<_>>().into_iter().collect();
        let written = Comment::query()
            .filter(self.shown())
            .filter(col("comments.anonymous").eq(false))
            .filter(col("comments.author_id").is_in(authors.clone()))
            .get()
            .await?;
        let mut answered: HashSet<u64> = written
            .iter()
            .filter(|row| row.author_id.is_some() && posts.get(&row.post_id).copied() == row.author_id)
            .filter_map(|row| row.root_id)
            .collect();
        let named: Vec<u64> = prefs::named_to(self.viewer, &authors).await?.into_iter().collect();
        let reacted: Vec<Reaction> = Reaction::query()
            .filter(Reaction::target_type.eq(reactions::COMMENT))
            .filter(Reaction::user_id.is_in(named))
            .get()
            .await?
            .into_iter()
            .collect();
        // Only replies this reader is shown: a reaction to another would tell of it.
        let targets: HashMap<u64, Comment> = Comment::query()
            .filter(self.shown())
            .filter(Comment::id.is_in(reacted.iter().map(|row| row.target_id).collect::<Vec<_>>()))
            .get()
            .await?
            .iter()
            .map(|row| (row.id, row.clone()))
            .collect();
        answered.extend(reacted.iter().filter_map(|reaction| {
            let target = targets.get(&reaction.target_id)?;
            (posts.get(&target.post_id) == Some(&reaction.user_id))
                .then_some(target.root_id)
                .flatten()
        }));

        Ok(
            col("comments.parent_id").is_null()
                & col("comments.id").is_not_in(answered.into_iter().collect::<Vec<_>>()),
        )
    }

    /// The discussions and branches the reader follows, muted branches apart.
    async fn followed(&self) -> laravel::Result<Condition> {
        let held = ThreadFollow::query()
            .filter(ThreadFollow::user_id.eq(self.viewer))
            .get()
            .await?;
        let (mut posts, mut branches, mut muted) = (Vec::new(), Vec::new(), Vec::new());
        for row in held.iter() {
            match (row.mode.as_str(), u64::try_from(row.root_id).unwrap_or_default()) {
                (follows::MUTE, root) => muted.push(root),
                (_, follows::WHOLE_POST) => posts.push(row.post_id),
                (_, root) => branches.push(root),
            }
        }
        let wanted = col("comments.post_id").is_in(posts) | col("comments.root_id").is_in(branches);

        Ok(wanted & col("comments.root_id").is_not_in(muted))
    }

    /// Replies written after the words of their post were last changed.
    async fn after_edit(&self) -> laravel::Result<Condition> {
        let edited = Post::query()
            .filter(col("posts.id").is_in(db::table("comments").select(["post_id"])))
            .filter(col("posts.edited_at").is_not_null())
            .filter(self.readable())
            .get()
            .await?;
        let mut any = col("comments.id").is_null();
        for post in edited.iter() {
            if let Some(at) = post.edited_at {
                any |= col("comments.post_id").eq(post.id) & col("comments.created_at").gt(at);
            }
        }

        Ok(any)
    }

    async fn narrowed(&self, filters: &Filters) -> laravel::Result<Condition> {
        let none = || col("comments.id").is_null();
        let mut wanted = self.shown();
        if !filters.post.is_empty() {
            let post = Post::first_where(Post::public_id.eq(filters.post.as_str())).await?;
            wanted &= post.map_or_else(none, |post| col("comments.post_id").eq(post.id));
        }
        if !filters.root.is_empty() {
            let root = filters.root.parse::<u64>().ok();
            wanted &= root.map_or_else(none, |root| col("comments.root_id").eq(root));
        }
        if !filters.by.is_empty() {
            let handle = filters.by.trim_start_matches('@').to_ascii_lowercase();
            let profile = Profile::first_where(Profile::handle.eq(handle)).await?;
            wanted &= profile.map_or_else(none, |profile| {
                let named = col("comments.anonymous").eq(false) | col("comments.author_id").eq(self.viewer);
                col("comments.author_id").eq(profile.user_id) & named
            });
        }
        match filters.replies.as_str() {
            "mine" => wanted &= col("comments.author_id").eq(self.viewer),
            "to_me" => {
                let mine = db::table("comments")
                    .select(["id"])
                    .filter(col("comments.author_id").eq(self.viewer));
                wanted = wanted & col("comments.parent_id").is_in(mine) & col("comments.author_id").ne(self.viewer);
            }
            "unanswered" => wanted &= self.unanswered(None),
            _ => {}
        }
        match filters.visibility.as_str() {
            "thread" => wanted &= col("comments.visibility").eq(EVERY_READER),
            "post_author" => wanted &= col("comments.visibility").ne(EVERY_READER),
            _ => {}
        }
        match filters.only.as_str() {
            "questions" => {
                wanted = wanted & col("comments.is_question").eq(true) & col("comments.parent_id").is_null();
            }
            "links" => {
                wanted &= col("comments.body").contains("http://") | col("comments.body").contains("https://");
            }
            "mentions" => {
                let named: Vec<u64> = CommentAddressee::query()
                    .filter(CommentAddressee::user_id.eq(self.viewer))
                    .filter(col("comment_addressees.kind").eq(MENTION))
                    .get()
                    .await?
                    .iter()
                    .map(|row| row.comment_id)
                    .collect();
                wanted = wanted & col("comments.id").is_in(named) & self.unanswered(Some(self.viewer));
            }
            "unanswered_by_author" => wanted &= self.untouched_by_author().await?,
            "after_edit" => wanted &= self.after_edit().await?,
            "followed" => wanted &= self.followed().await?,
            _ => {}
        }

        Ok(wanted)
    }
}

async fn reader(viewer: u64) -> laravel::Result<Reader> {
    Ok(Reader {
        viewer,
        blocked: blocked_with(viewer).await?,
    })
}

pub async fn count(viewer: u64, filters: &Filters) -> laravel::Result<u64> {
    let wanted = reader(viewer).await?.narrowed(filters).await?;

    Comment::query().filter(wanted).count().await
}

/// The newest matches below `before`, and where the next page starts.
pub async fn page(viewer: u64, filters: &Filters, before: Option<u64>) -> laravel::Result<(Vec<Found>, Option<u64>)> {
    let reader = reader(viewer).await?;
    let mut query = Comment::query().filter(reader.narrowed(filters).await?);
    if let Some(before) = before {
        query = query.filter(Comment::id.lt(before));
    }
    let mut rows: Vec<Comment> = query
        .order_by(Comment::id.desc())
        .limit(PER_PAGE as u64 + 1)
        .get()
        .await?
        .into_iter()
        .collect();
    let next = (rows.len() > PER_PAGE).then(|| rows[PER_PAGE - 1].id);
    rows.truncate(PER_PAGE);

    let posts: HashMap<u64, Post> = Post::query()
        .filter(Post::id.is_in(rows.iter().map(|row| row.post_id).collect::<Vec<_>>()))
        .get()
        .await?
        .iter()
        .map(|post| (post.id, post.clone()))
        .collect();
    let mut wanted: Vec<u64> = rows.iter().filter_map(|row| row.author_id).collect();
    wanted.extend(posts.values().map(|post| post.author_id));
    let names: HashMap<u64, String> = User::query()
        .filter(User::id.is_in(wanted))
        .get()
        .await?
        .iter()
        .map(|user| (user.id, user.name.clone()))
        .collect();
    let texts: Vec<&str> = rows.iter().map(|row| row.body.as_str()).collect();
    let hidden = hidden_among(&reader.blocked, &texts).await?;
    let someone = laravel::lang::get!("posts.mention_someone");
    let mut words: HashMap<u64, String> = HashMap::new();
    for post in posts.values() {
        words.insert(post.id, super::excerpt(&mentions::words(post, viewer).await?));
    }

    let found = rows
        .iter()
        .filter_map(|row| {
            let post = posts.get(&row.post_id)?;

            Some(Found {
                id: row.id,
                excerpt: super::excerpt(&without_handles(&row.body, &hidden, &someone)),
                name: row
                    .author_id
                    .filter(|_| !row.anonymous)
                    .and_then(|author| names.get(&author).cloned()),
                post: post.public_id.clone(),
                post_excerpt: words.get(&post.id).cloned().unwrap_or_default(),
                post_author: names.get(&post.author_id).cloned().unwrap_or_default(),
                created_at: row.created_at,
                private: row.visibility != EVERY_READER,
                question: row.is_question,
                solved: row.resolved_at.is_some(),
            })
        })
        .collect();

    Ok((found, next))
}
