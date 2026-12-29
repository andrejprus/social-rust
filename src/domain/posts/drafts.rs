//! Unfinished posts: finding them, putting them aside, going back to a kept point, trying a
//! branch beside the original and settling two versions of one text. Everything here is for
//! the author alone.

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;

use super::audience::{self, Choice};
use super::content::{self, Block};
use super::list::{excerpt, pointed};
use super::mentions;
use super::merge::{self, Difference, Piece};
use super::revisions::{self, About};
use super::view::{self, ViewBlock};
use super::{advance, owned, write};
use crate::config::posts::PostsConfig;
use crate::domain::friends::Page;
use crate::domain::media;
use crate::models::{Audience, MediaAsset, Post, PostFormat, PostRevision, PostStage, PostTopic, RevisionKind};

const PER_PAGE: u64 = 20;
/// A draft nobody touched for this long counts as abandoned.
pub const ABANDONED_DAYS: i64 = 30;
/// The most drafts that branch from one.
const MAX_BRANCHES: u64 = 10;
/// Kept points on one screen.
const POINTS_PER_PAGE: u64 = 20;
pub const MAX_PURPOSE: usize = 200;
pub const MAX_NAME: usize = 100;

/// How far along a draft is: words, described pictures, topics and somebody to read it.
pub fn readiness(blocks: &[Block], topics: &[String], choice: &Choice) -> i64 {
    if blocks.is_empty() {
        return 0;
    }
    let words = content::length(blocks) > 0;
    let described = content::walk(blocks)
        .into_iter()
        .all(|block| !matches!(block, Block::Image { alt, .. } if alt.is_empty()));

    i64::from(words) * 40
        + i64::from(described) * 20
        + i64::from(!topics.is_empty()) * 20
        + i64::from(choice.audience != Audience::OnlyMe) * 20
}

fn editable(post: &Post) -> bool {
    matches!(post.stage, PostStage::Draft | PostStage::Shelved)
}

async fn topics_of(post: u64) -> laravel::Result<Vec<String>> {
    Ok(PostTopic::query()
        .filter(PostTopic::post_id.eq(post))
        .order_by(PostTopic::topic)
        .get()
        .await?
        .iter()
        .map(|row| row.topic.clone())
        .collect())
}

/// Makes `blocks` the text of a draft whose version was already advanced.
async fn set_content(post: &mut Post, blocks: &[Block]) -> laravel::Result<()> {
    revisions::append(post, post.author_id, blocks, RevisionKind::Draft, About::default()).await?;
    write::attach(post.id, blocks).await?;
    mentions::sync(post, blocks).await?;
    let readiness = readiness(blocks, &topics_of(post.id).await?, &audience::stored(post).await?);
    update!(post {
        plain_text: content::plain_text(blocks),
        format: content::format(blocks),
        readiness: readiness,
    })
    .await?;

    Ok(())
}

/// What the server holds when a save arrives too late, and how the two fit together.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub version: i64,
    pub pieces: Vec<Piece>,
    pub language: String,
    pub topics: Vec<String>,
    pub choice: Choice,
    /// The pictures attached now, with their addresses.
    pub pictures: Vec<ViewBlock>,
    /// The stored text, which the next save starts from once this is settled.
    pub theirs: Vec<Block>,
}

/// Merges `mine`, written from the version `seen`, with what was saved since. `base` is the
/// text the composer last had acknowledged; without any it has only its first save behind it,
/// whose answer may never have arrived.
pub async fn conflict(
    author: u64,
    public_id: &str,
    seen: i64,
    base: Option<Vec<Block>>,
    mine: Vec<Block>,
) -> laravel::Result<Option<Conflict>> {
    let Some(post) = owned(author, public_id).await?.filter(editable) else {
        return Ok(None);
    };
    let base = match base {
        _ if seen == 0 => revisions::first(&post).await?,
        Some(base) => Some(content::normalize(base)),
        None => revisions::at(&post, seen).await?,
    };
    let theirs = revisions::blocks_of(&post).await?;

    let mine = content::normalize(mine);
    let pieces = merge::merge(base.as_deref(), &mine, &theirs);
    // Both revisions of a clash stay to go back to, however the author settles it.
    if pieces.iter().any(|piece| matches!(piece, Piece::Conflict { .. })) {
        let config = laravel::config();
        let limits = config.section::<PostsConfig>();
        revisions::keep(&post, author, &theirs, None).await?;
        if content::check(&mine, limits.max_chars, limits.max_images).is_ok()
            && write::pictures_usable(author, &mine).await?
        {
            revisions::keep(&post, author, &mine, None).await?;
        }
    }

    Ok(Some(Conflict {
        version: post.version,
        pieces,
        language: post.language.clone(),
        topics: topics_of(post.id).await?,
        choice: audience::stored(&post).await?,
        pictures: view::pictures(&post, None).await?,
        theirs,
    }))
}

/// Puts a draft aside or takes it up again. `false` if there is no such draft.
pub async fn shelve(author: u64, public_id: &str, aside: bool) -> laravel::Result<bool> {
    let Some(mut post) = owned(author, public_id).await?.filter(editable) else {
        return Ok(false);
    };
    let stage = if aside { PostStage::Shelved } else { PostStage::Draft };
    update!(post { stage: stage }).await?;

    Ok(true)
}

/// The other drafts of the same beginning: the one branched from and its branches.
pub async fn family(post: &Post) -> laravel::Result<Vec<Post>> {
    let root = post.forked_from_id.unwrap_or(post.id);

    Ok(Post::query()
        .filter(Post::author_id.eq(post.author_id))
        .filter(col("posts.id").eq(root) | col("posts.forked_from_id").eq(root))
        .filter(col("posts.id").ne(post.id))
        .filter(col("posts.stage").ne("trashed"))
        .order_by(Post::id)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Once one of a family is published, the rest are no longer work in progress.
pub(crate) async fn shelve_others(post: &Post) -> laravel::Result<()> {
    for mut other in family(post).await? {
        if other.stage == PostStage::Draft {
            update!(other {
                stage: PostStage::Shelved
            })
            .await?;
        }
    }

    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Forked {
    Done(String),
    NotFound,
    TooMany,
}

/// Starts another take on a draft, leaving the draft as it is.
pub async fn fork(author: u64, public_id: &str, purpose: &str) -> laravel::Result<Forked> {
    let purpose = purpose.trim().to_owned();
    db::transaction(async |_| {
        let Some(source) = owned(author, public_id).await?.filter(editable) else {
            return Ok(Forked::NotFound);
        };
        let root = source.forked_from_id.unwrap_or(source.id);
        let branches = Post::query()
            .filter(Post::author_id.eq(author))
            .filter(col("posts.forked_from_id").eq(root))
            .filter(col("posts.stage").ne("trashed"))
            .count()
            .await?;
        if branches >= MAX_BRANCHES {
            return Ok(Forked::TooMany);
        }
        let blocks = revisions::blocks_of(&source).await?;
        let topics = topics_of(source.id).await?;
        let choice = audience::stored(&source).await?;
        let mut branch = create!(Post {
            public_id: laravel::str::random(16),
            author_id: author,
            client_id: laravel::str::random(24),
            stage: PostStage::Draft,
            version: 1_i64,
            audience: source.audience.clone(),
            comment_audience: source.comment_audience.clone(),
            language: source.language.clone(),
            plain_text: "",
            forked_from_id: Some(root),
            branch_purpose: Some(purpose.clone()),
        })
        .await?;
        audience::store(&mut branch, &choice).await?;
        write::label(branch.id, &topics).await?;
        set_content(&mut branch, &blocks).await?;
        super::cards::copy(source.id, branch.id).await?;
        super::cards::sync(&branch, &blocks).await?;

        Ok(Forked::Done(branch.public_id.clone()))
    })
    .await
}

/// One draft of a family, as a list names it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sibling {
    pub id: String,
    pub excerpt: String,
    pub purpose: Option<String>,
    pub stage: PostStage,
    pub version: i64,
    pub updated_at: Timestamp,
}

pub fn sibling(post: &Post) -> Sibling {
    Sibling {
        id: post.public_id.clone(),
        excerpt: excerpt(&post.plain_text),
        purpose: post.branch_purpose.clone(),
        stage: post.stage,
        version: post.version,
        updated_at: post.updated_at,
    }
}

#[derive(Debug, Serialize)]
pub struct Row {
    pub key: String,
    pub difference: Difference,
    pub here: Option<ViewBlock>,
    pub there: Option<ViewBlock>,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub here: Sibling,
    pub there: Sibling,
    /// Whether changes can still be taken into this one.
    pub editable: bool,
    pub rows: Vec<Row>,
}

/// Two drafts of one family of the author.
async fn pair(author: u64, public_id: &str, with: &str) -> laravel::Result<Option<(Post, Post)>> {
    let Some(here) = owned(author, public_id).await? else {
        return Ok(None);
    };
    let there = family(&here).await?.into_iter().find(|post| post.public_id == with);

    Ok(there.map(|there| (here, there)))
}

async fn one(block: Option<Block>, post: &Post) -> laravel::Result<Option<ViewBlock>> {
    let Some(block) = block else {
        return Ok(None);
    };

    Ok(view::shown(vec![block], view::pictures(post, None).await?).pop())
}

pub async fn compare(author: u64, public_id: &str, with: &str) -> laravel::Result<Option<Comparison>> {
    let Some((here, there)) = pair(author, public_id, with).await? else {
        return Ok(None);
    };
    let pairs = merge::compare(
        &revisions::blocks_of(&here).await?,
        &revisions::blocks_of(&there).await?,
    );
    let mut rows = Vec::new();
    for pair in pairs {
        rows.push(Row {
            key: pair.key,
            difference: pair.difference,
            here: one(pair.here, &here).await?,
            there: one(pair.there, &there).await?,
        });
    }

    Ok(Some(Comparison {
        editable: editable(&here),
        here: sibling(&here),
        there: sibling(&there),
        rows,
    }))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Taken {
    Done,
    NotFound,
    /// Either draft changed since the comparison was shown.
    Stale,
    Content(content::ContentError),
}

/// Takes exactly the chosen differences of another draft of the family into this one.
pub async fn take(
    author: u64,
    public_id: &str,
    with: &str,
    keys: &[String],
    version: i64,
    with_version: i64,
) -> laravel::Result<Taken> {
    db::transaction(async |_| {
        let Some((mut here, there)) = pair(author, public_id, with).await? else {
            return Ok(Taken::NotFound);
        };
        if !editable(&here) {
            return Ok(Taken::NotFound);
        }
        if here.version != version || there.version != with_version {
            return Ok(Taken::Stale);
        }
        let before = revisions::blocks_of(&here).await?;
        let merged = merge::take(&before, &revisions::blocks_of(&there).await?, keys);
        let config = laravel::config();
        let limits = config.section::<PostsConfig>();
        if let Err(error) = content::check(&merged, limits.max_chars, limits.max_images) {
            return Ok(Taken::Content(error));
        }
        revisions::keep(&here, author, &before, None).await?;
        if !advance(&mut here, version).await? {
            return Ok(Taken::Stale);
        }
        set_content(&mut here, &merged).await?;

        Ok(Taken::Done)
    })
    .await
}

/// A kept state of a draft that can be gone back to.
#[derive(Debug, Serialize)]
pub struct Point {
    pub id: u64,
    /// Given by the author; a checkpoint the composer kept has none.
    pub name: Option<String>,
    pub excerpt: String,
    pub pictures: usize,
    pub at: Timestamp,
}

/// The kept states of a draft, newest first, a page at a time: every named one stays listed.
pub async fn points(post: &Post) -> laravel::Result<Page<Point>> {
    let rows: Paginator<PostRevision> = PostRevision::query()
        .filter(PostRevision::post_id.eq(post.id))
        .filter(col("post_revisions.kind").eq("checkpoint"))
        .order_by(PostRevision::number.desc())
        .paginate(POINTS_PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let items = rows
        .into_items()
        .into_iter()
        .map(|revision| Point {
            id: revision.id,
            name: revision.checkpoint_name.clone(),
            excerpt: excerpt(&revision.plain_text),
            pictures: content::media_of(&revisions::parse(&revision)).len(),
            at: revision.created_at,
        })
        .collect();

    Ok(Page {
        items,
        total,
        previous,
        next,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Done,
    NotFound,
    Empty,
}

/// Names the draft as it stands, to come back to.
pub async fn name_point(author: u64, public_id: &str, name: &str) -> laravel::Result<Named> {
    let name = name.trim().to_owned();
    db::transaction(async |_| {
        let Some(post) = owned(author, public_id).await?.filter(editable) else {
            return Ok(Named::NotFound);
        };
        let blocks = revisions::blocks_of(&post).await?;
        if blocks.is_empty() {
            return Ok(Named::Empty);
        }
        revisions::keep(&post, author, &blocks, Some(name.clone())).await?;

        Ok(Named::Done)
    })
    .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    /// With the number of pictures that are gone for good.
    Done(usize),
    NotFound,
    Stale,
}

/// Brings a kept state back. What is there now is kept first, so this can be undone.
/// The blocks without the pictures that are not among `there`.
fn without_lost(blocks: Vec<Block>, there: &[u64]) -> Vec<Block> {
    blocks
        .into_iter()
        .filter_map(|mut block| match &mut block {
            Block::Image { media, .. } => there.contains(media).then_some(block),
            Block::Poll { poll, .. } => {
                for option in &mut poll.options {
                    option.media = option.media.filter(|media| there.contains(media));
                }
                Some(block)
            }
            Block::Columns { columns, .. } => {
                for column in columns {
                    column.blocks = without_lost(std::mem::take(&mut column.blocks), there);
                }
                Some(block)
            }
            _ => Some(block),
        })
        .collect()
}

pub async fn restore(author: u64, public_id: &str, point: u64, version: i64) -> laravel::Result<Restored> {
    db::transaction(async |_| {
        let Some(mut post) = owned(author, public_id).await?.filter(editable) else {
            return Ok(Restored::NotFound);
        };
        let Some(revision) = PostRevision::first_where(PostRevision::id.eq(point) & PostRevision::post_id.eq(post.id))
            .await?
            .filter(|revision| revision.kind == RevisionKind::Checkpoint)
        else {
            return Ok(Restored::NotFound);
        };
        if post.version != version {
            return Ok(Restored::Stale);
        }
        let blocks = revisions::parse(&revision);
        // Pictures deleted meanwhile cannot come back; everything else does.
        let mut there = Vec::new();
        for media in content::media_of(&blocks) {
            if MediaAsset::find(media)
                .await?
                .is_some_and(|asset| asset.owner_id == author)
            {
                there.push(media);
            }
        }
        let missing = content::media_of(&blocks).len() - there.len();
        let kept = content::normalize(without_lost(blocks, &there));
        revisions::keep(&post, author, &revisions::blocks_of(&post).await?, None).await?;
        if !advance(&mut post, version).await? {
            return Ok(Restored::Stale);
        }
        set_content(&mut post, &kept).await?;

        Ok(Restored::Done(missing))
    })
    .await
}

/// What to list of one's drafts. A value nobody offers matches nothing.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Filters {
    /// Empty for one's own, `editorial` for those written with others.
    pub scope: String,
    /// Words the draft holds.
    pub q: String,
    /// Empty for those being worked on, `shelved`, `abandoned` or `pending`.
    pub state: String,
    /// Empty for the latest first, `readiness` for the most finished first.
    pub sort: String,
}

/// Drafts of `author` that hold anything at all.
fn holding(author: u64) -> Condition {
    col("posts.author_id").eq(author)
        & (col("posts.stage").eq("draft") | col("posts.stage").eq("shelved"))
        & (col("posts.plain_text").ne("")
            | col("posts.id").is_in(db::table("post_attachments").select(["post_id"]))
            | pointed())
}

fn abandoned_before() -> Timestamp {
    laravel::now().timestamp() - (ABANDONED_DAYS * 24).hours()
}

fn matching(author: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    // Scope and words narrow before anything is counted, so nothing of another account can
    // be found by searching.
    let mut wanted = holding(author);
    wanted &= match filters.scope.as_str() {
        "" => col("posts.author_id").eq(author),
        // Pages and co-authors are not built, so nothing is written with others yet.
        _ => nothing(),
    };
    if !filters.q.trim().is_empty() {
        wanted &= col("posts.plain_text").contains(filters.q.trim());
    }
    wanted &= match filters.state.as_str() {
        "" => col("posts.stage").eq("draft"),
        "shelved" => col("posts.stage").eq("shelved"),
        "abandoned" => col("posts.updated_at").lt(abandoned_before()),
        "pending" => col("posts.id").is_in(
            db::table("post_attachments").select(["post_id"]).filter(
                col("post_attachments.media_asset_id").is_in(
                    db::table("media_assets")
                        .select(["id"])
                        .filter(col("media_assets.status").ne("ready")),
                ),
            ),
        ),
        _ => nothing(),
    };

    wanted
}

pub async fn count(author: u64, filters: &Filters) -> laravel::Result<u64> {
    Post::query().filter(matching(author, filters)).count().await
}

/// Every draft of the author, whatever its state.
pub async fn total(author: u64) -> laravel::Result<u64> {
    Post::query().filter(holding(author)).count().await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub id: String,
    pub excerpt: String,
    pub stage: PostStage,
    pub format: PostFormat,
    pub readiness: i64,
    pub purpose: Option<String>,
    pub updated_at: Timestamp,
}

pub async fn list(author: u64, filters: &Filters) -> laravel::Result<Page<Listed>> {
    let mut query = Post::query().filter(matching(author, filters));
    if filters.sort == "readiness" {
        query = query.order_by(Post::readiness.desc());
    }
    let rows: Paginator<Post> = query
        .order_by(Post::updated_at.desc())
        .order_by(Post::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let items = rows
        .into_items()
        .into_iter()
        .map(|post| Listed {
            excerpt: excerpt(&post.plain_text),
            id: post.public_id,
            stage: post.stage,
            format: post.format,
            readiness: post.readiness,
            purpose: post.branch_purpose,
            updated_at: post.updated_at,
        })
        .collect();

    Ok(Page {
        items,
        total,
        previous,
        next,
    })
}

/// Uploaded pictures that nothing shows any more. A fresh upload is left alone: it may be on
/// its way into a draft.
async fn unused_ids(author: u64) -> laravel::Result<Vec<u64>> {
    let used = revisions::pictures_in_use(author).await?;
    let settled = laravel::now().timestamp() - 1.hours();

    Ok(MediaAsset::query()
        .filter(MediaAsset::owner_id.eq(author))
        .get()
        .await?
        .iter()
        .filter(|asset| !used.contains(&asset.id) && asset.created_at < settled)
        .map(|asset| asset.id)
        .collect())
}

pub async fn unused(author: u64) -> laravel::Result<usize> {
    Ok(unused_ids(author).await?.len())
}

/// Deletes them and says how many went.
pub async fn free_unused(author: u64) -> laravel::Result<usize> {
    let files = db::transaction(async |_| revisions::release(author, unused_ids(author).await?).await).await?;
    let freed = files.len();
    media::delete_files(files).await?;

    Ok(freed)
}
