//! The replies of one post as a page shows them: branches a page at a time, one reply with its
//! way to it, the talk of two people, and what folding left out. Everything is cut from the
//! tree of what the reader may see.

use std::collections::{HashMap, HashSet};

use laravel::db::col;
use laravel::lang;
use laravel::time::Timestamp;
use serde::Serialize;

use super::controls::{self, Settings};
use super::curation;
use super::follows;
use super::promotion;
use super::tree::{self, Tree};
use super::{Access, Closed, MAX_BODY, excerpt, hidden_handles, quote, without_handles};
use crate::domain::feed::prefs;
use crate::domain::posts::{life, mentions};
use crate::domain::privacy::profile::may_see_card;
use crate::domain::reactions;
use crate::models::{
    AVATAR_PATH, Comment, CommentAddressee, CommentHide, CommentLink, CommentMark, CommentRead, MENTION, MarkKind,
    POST_AUTHOR_ONLY, Profile, ThreadState, User,
};

pub const ROOTS_PER_PAGE: usize = 20;
/// A branch with no more replies than this is sent whole.
const WHOLE: u64 = 20;
/// Of a longer one, this many direct replies show before more are asked for.
const FIRST: usize = 3;
/// The most replies sent at once.
const MOST: usize = 200;
/// Neighbours shown on either side of a reply that was linked to.
const AROUND: usize = 2;

/// Where the next branches start. `as_of` is the newest reply there was when reading began:
/// later ones move no branch, so no branch is sent twice or skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub activity: Timestamp,
    pub id: u64,
    pub as_of: u64,
}

impl Cursor {
    pub fn encode(&self) -> String {
        format!("{}.{}.{}", self.activity.as_microsecond(), self.id, self.as_of)
    }

    pub fn decode(value: &str) -> Option<Self> {
        let mut parts = value.split('.');
        let activity = Timestamp::from_microsecond(parts.next()?.parse().ok()?).ok()?;
        let id = parts.next()?.parse().ok()?;
        let as_of = parts.next()?.parse().ok()?;

        parts.next().is_none().then_some(Self { activity, id, as_of })
    }
}

/// What of the thread is asked for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wanted {
    /// Replies within a branch run from the newest.
    pub newest_first: bool,
    pub cursor: Option<Cursor>,
    /// One reply with the way to it, asked for by its address.
    pub focus: Option<u64>,
    /// One that has to be on the page: the reply just written.
    pub highlight: Option<u64>,
    /// Only what the writers of these two replies said in their branch.
    pub between: Option<(u64, u64)>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub name: String,
    /// Where their card is the reader's to see.
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Answered {
    pub id: u64,
    /// Nothing for an anonymous reply or one the reader is not shown.
    pub name: Option<String>,
    pub anonymous: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quoted {
    /// Nothing where the words may not be shown.
    pub text: Option<String>,
    /// The words are no longer in the source.
    pub changed: bool,
    /// The reply quoted; nothing for a quote of the post.
    pub source: Option<i64>,
    /// The reader can go to where the words stand.
    pub available: bool,
}

#[derive(Debug, Serialize)]
pub struct Picture {
    pub url: String,
    pub width: i64,
    pub height: i64,
    pub alt: String,
}

/// One reply as one reader gets it. A `gone` one is an empty place that holds the replies
/// under it.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub depth: usize,
    /// Shown replies anywhere below, whether they are on the page or not.
    pub replies: u64,
    /// Of those, the ones new or edited since the reader saw them.
    pub new_below: u64,
    pub gone: bool,
    /// Nothing for an anonymous reply, to everybody: its writer is told by `own`.
    pub author: Option<Person>,
    pub anonymous: bool,
    pub own: bool,
    pub by_post_author: bool,
    pub body: String,
    /// The words as their writer put them, where those shown differ; for the writer alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// The reader put it out of their own sight.
    pub hidden: bool,
    pub created_at: Option<Timestamp>,
    pub edited_at: Option<Timestamp>,
    pub note: Option<String>,
    pub version: i64,
    /// Read only by the post author and whoever started the branch.
    pub private: bool,
    pub replying_to: Option<Answered>,
    /// The handles of others it names.
    pub to: Vec<String>,
    pub quote: Option<Quoted>,
    pub image: Option<Picture>,
    /// `new`, or `edited` since the reader saw it.
    pub unread: Option<&'static str>,
    pub reactions: Option<reactions::Summary>,
    /// Asks something; on the first reply of a branch.
    pub question: bool,
    pub solved: bool,
    pub marks: Vec<Marked>,
    /// Other branches the post author linked to this reply.
    pub related: Vec<Related>,
}

/// A mark as a page shows it. Who made it is not told.
#[derive(Debug, Serialize)]
pub struct Marked {
    pub kind: MarkKind,
    pub note: Option<String>,
    /// Another has taken its place; said of solutions.
    pub earlier: bool,
}

#[derive(Debug, Serialize)]
pub struct Related {
    pub id: u64,
    /// Nothing for an anonymous reply.
    pub name: Option<String>,
    pub excerpt: String,
}

/// One branch.
#[derive(Debug, Serialize)]
pub struct Branch {
    pub id: u64,
    /// `auto`, `open` or `closed`, as the reader left it.
    pub view: String,
    /// Where they stopped in it.
    pub position: Option<i64>,
    /// What they chose about following it.
    pub follow: Option<follows::Choice>,
    /// Where the questions about making a post of it stand, as far as the reader is told.
    pub promotion: Option<promotion::Standing>,
    /// Replies in it whose own replies they folded.
    pub folded: Vec<u64>,
    /// In reading order, parents before their replies.
    pub nodes: Vec<View>,
}

/// One page of branches, as the infinite scroll reads it.
#[derive(Debug, Serialize)]
pub struct Roots {
    pub data: Vec<Branch>,
    #[serde(skip)]
    pub next: Option<String>,
    #[serde(skip)]
    pub current: Option<String>,
}

/// What the thread says of itself.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// Shown replies in all.
    pub total: u64,
    /// New or edited since the reader saw them, muted branches apart.
    pub unread: u64,
    /// Of those, the ones that are new.
    pub unread_new: u64,
    /// The reader has read this discussion before.
    pub returning: bool,
    /// The branch whose writers are asked about a post, the reader among them.
    pub asked: Option<u64>,
    /// What the reader chose about following the whole discussion.
    pub follow: Option<follows::Choice>,
    /// Why no reply is taken: `post`, `audience`, `not_yet`, `ended` or `mentioned`.
    pub closed: Option<&'static str>,
    /// The one branch that still takes replies after the closing time.
    pub open_root: Option<u64>,
    pub opens_at: Option<Timestamp>,
    pub closes_at: Option<Timestamp>,
    /// What the author said on closing, once it is closed.
    pub closing_note: Option<String>,
    /// What the post author may change, for them alone.
    pub settings: Option<Settings>,
    /// The reply its author put first.
    pub pinned: Option<Related>,
    /// The reader may add editorial notes.
    pub editor: bool,
    /// `chronological` or `newest_first`.
    pub order: &'static str,
    /// The first reply the post author put their name to.
    pub author_first: Option<u64>,
    /// The reply linked to; `missing` where the reader is not shown it.
    pub focus: Option<u64>,
    pub missing: bool,
    /// The two whose talk is shown.
    pub between: Option<Vec<String>>,
    /// The reader wrote the post.
    pub post_author: bool,
    pub latest: u64,
    pub limit: usize,
    /// The reader takes single keys for moving about.
    pub keys: bool,
    /// The reply just written or corrected.
    pub written: Option<u64>,
}

struct Loaded {
    rows: HashMap<u64, Comment>,
    tree: Tree,
    latest: u64,
}

async fn load(access: &Access, newest_first: bool, as_of: Option<u64>) -> laravel::Result<Loaded> {
    let rows = access.rows().await?;
    let latest = rows.iter().map(|row| row.id).max().unwrap_or(0);
    let taken = access.tree_rows(&rows).await?;
    let tree = tree::build(&taken, newest_first, as_of.unwrap_or(latest));

    Ok(Loaded {
        rows: rows.into_iter().map(|row| (row.id, row)).collect(),
        tree,
        latest,
    })
}

async fn seen(viewer: u64, ids: &[u64]) -> laravel::Result<HashMap<u64, i64>> {
    Ok(CommentRead::query()
        .filter(CommentRead::user_id.eq(viewer))
        .filter(CommentRead::comment_id.is_in(ids.to_vec()))
        .get()
        .await?
        .iter()
        .map(|row| (row.comment_id, row.seen_version))
        .collect())
}

/// Whether the reader has not had these words in front of them.
pub(super) fn unread(viewer: u64, row: &Comment, seen: Option<i64>) -> Option<&'static str> {
    if row.author_id == Some(viewer) {
        return None;
    }
    match seen {
        None => Some("new"),
        Some(version) if version < row.body_version => Some("edited"),
        Some(_) => None,
    }
}

struct People {
    users: HashMap<u64, User>,
    handles: HashMap<u64, String>,
    cards: HashSet<u64>,
}

impl People {
    async fn of(viewer: u64, ids: Vec<u64>) -> laravel::Result<Self> {
        let ids: HashSet<u64> = ids.into_iter().collect();
        let ids: Vec<u64> = ids.into_iter().collect();
        let users: HashMap<u64, User> = User::query()
            .filter(User::id.is_in(ids.clone()))
            .get()
            .await?
            .iter()
            .map(|user| (user.id, user.clone()))
            .collect();
        let handles = Profile::query()
            .filter(Profile::user_id.is_in(ids))
            .get()
            .await?
            .iter()
            .map(|profile| (profile.user_id, profile.handle.clone()))
            .collect();
        let mut cards = HashSet::new();
        for user in users.values() {
            if may_see_card(user, Some(viewer)).await? {
                cards.insert(user.id);
            }
        }

        Ok(Self { users, handles, cards })
    }

    fn name(&self, id: u64) -> Option<String> {
        self.users.get(&id).map(|user| user.name.clone())
    }

    fn person(&self, id: u64) -> Option<Person> {
        let user = self.users.get(&id)?;
        let shown = self.cards.contains(&id);

        Some(Person {
            name: user.name.clone(),
            handle: shown.then(|| self.handles.get(&id).cloned()).flatten(),
            avatar_url: user
                .avatar
                .as_ref()
                .filter(|_| shown)
                .map(|path| format!("{AVATAR_PATH}/{path}")),
        })
    }
}

/// The replies `ids` as the reader gets them, in that order.
async fn views(access: &Access, loaded: &Loaded, ids: &[u64]) -> laravel::Result<Vec<View>> {
    let viewer = access.viewer;
    let shown = |id: u64| loaded.tree.nodes.get(&id).is_some_and(|node| node.row.shown);
    let found: Vec<&Comment> = ids
        .iter()
        .filter(|id| shown(**id))
        .filter_map(|id| loaded.rows.get(id))
        .collect();
    let mentioned: Vec<CommentAddressee> = CommentAddressee::query()
        .filter(CommentAddressee::comment_id.is_in(found.iter().map(|row| row.id).collect::<Vec<_>>()))
        .filter(col("comment_addressees.kind").eq(MENTION))
        .order_by(CommentAddressee::id)
        .get()
        .await?
        .into_iter()
        .collect();
    let mut wanted: Vec<u64> = found.iter().filter_map(|row| row.author_id).collect();
    wanted.extend(
        found
            .iter()
            .filter_map(|row| row.parent_id)
            .filter(|id| shown(*id))
            .filter_map(|id| loaded.rows.get(&id))
            .filter_map(|row| row.author_id),
    );
    wanted.extend(mentioned.iter().map(|row| row.user_id));
    let people = People::of(viewer, wanted).await?;
    let every = loaded.tree.reading_order();
    let read = seen(viewer, &every).await?;
    let mut below: HashMap<u64, u64> = HashMap::new();
    // Replies come after what they answer, so going backwards sums them up.
    for id in every.iter().rev() {
        let Some(node) = loaded.tree.nodes.get(id) else {
            continue;
        };
        let own = loaded
            .rows
            .get(id)
            .filter(|_| node.row.shown)
            .is_some_and(|row| unread(viewer, row, read.get(id).copied()).is_some());
        let total = below.get(id).copied().unwrap_or_default() + u64::from(own);
        if let Some(parent) = node.row.parent {
            *below.entry(parent).or_default() += total;
        }
    }
    // The words a quote may be taken from, as this reader has them.
    let quoted: Vec<&Comment> = found
        .iter()
        .filter_map(|row| row.quote_source_id)
        .filter_map(|id| u64::try_from(id).ok())
        .filter(|id| shown(*id))
        .filter_map(|id| loaded.rows.get(&id))
        .collect();
    let texts: Vec<&str> = found
        .iter()
        .chain(&quoted)
        .map(|row| row.body.as_str())
        .chain(found.iter().filter_map(|row| row.quote_text.as_deref()))
        .collect();
    let hidden = hidden_handles(access, &texts).await?;
    let someone = lang::get!("posts.mention_someone");
    let of_post = found
        .iter()
        .any(|row| row.quote_source_id.is_none() && row.quote_text.is_some());
    let post_words = match of_post {
        true => mentions::words(&access.post, viewer).await?,
        false => String::new(),
    };
    // Words since removed from the post are shown to others only as far as its history is.
    let outdated = |row: &Comment| {
        row.quote_source_id.is_none()
            && row.author_id != Some(viewer)
            && row
                .quote_text
                .as_deref()
                .is_some_and(|quoted| quote::find(&post_words, quoted).is_none())
    };
    let past = match viewer != access.post.author_id && found.iter().any(|row| outdated(row)) {
        true => life::past_words(&access.post, viewer).await?,
        false => Vec::new(),
    };
    let words = |row: &Comment| without_handles(&row.body, &hidden, &someone);
    let numbers: Vec<u64> = found.iter().map(|row| row.id).collect();
    let put_away: HashSet<u64> = CommentHide::query()
        .filter(CommentHide::user_id.eq(viewer))
        .filter(CommentHide::comment_id.is_in(numbers.clone()))
        .get()
        .await?
        .iter()
        .map(|row| row.comment_id)
        .collect();
    let marks: Vec<CommentMark> = CommentMark::query()
        .filter(CommentMark::comment_id.is_in(numbers.clone()))
        .order_by(CommentMark::id)
        .get()
        .await?
        .into_iter()
        .collect();
    let links: Vec<CommentLink> = CommentLink::query()
        .filter(CommentLink::from_id.is_in(numbers.clone()) | CommentLink::to_id.is_in(numbers.clone()))
        .order_by(CommentLink::id)
        .get()
        .await?
        .into_iter()
        .collect();
    // The other end of each link, where this reader is shown it.
    let ends: Vec<&Comment> = links
        .iter()
        .flat_map(|link| [link.from_id, link.to_id])
        .filter(|id| shown(*id))
        .filter_map(|id| loaded.rows.get(&id))
        .collect();
    let end_authors = People::of(viewer, ends.iter().filter_map(|row| row.author_id).collect()).await?;
    let end_texts: Vec<&str> = ends.iter().map(|row| row.body.as_str()).collect();
    let end_hidden = hidden_handles(access, &end_texts).await?;
    let related = |id: u64| -> Vec<Related> {
        links
            .iter()
            .filter_map(|link| match id {
                id if id == link.from_id => Some(link.to_id),
                id if id == link.to_id => Some(link.from_id),
                _ => None,
            })
            .filter_map(|other| ends.iter().find(|row| row.id == other))
            .map(|row| Related {
                id: row.id,
                name: row
                    .author_id
                    .filter(|_| !row.anonymous)
                    .and_then(|author| end_authors.name(author)),
                excerpt: excerpt(&without_handles(&row.body, &end_hidden, &someone)),
            })
            .collect()
    };
    let mut reacted = reactions::summaries(viewer, reactions::COMMENT, &numbers, &access.post).await?;

    Ok(ids
        .iter()
        .filter_map(|id| {
            let node = loaded.tree.nodes.get(id)?;
            let empty = View {
                id: *id,
                parent_id: node.row.parent,
                depth: node.depth,
                replies: node.replies,
                new_below: below.get(id).copied().unwrap_or_default(),
                gone: true,
                ..View::default()
            };
            let Some(row) = loaded.rows.get(id).filter(|_| node.row.shown) else {
                return Some(empty);
            };
            let own = row.author_id == Some(viewer);
            let replying_to = row.parent_id.map(|parent| {
                let answered = loaded.rows.get(&parent).filter(|_| shown(parent));
                let anonymous = answered.is_some_and(|row| row.anonymous);
                Answered {
                    id: parent,
                    name: answered
                        .filter(|row| !row.anonymous)
                        .and_then(|row| row.author_id)
                        .and_then(|author| people.name(author)),
                    anonymous,
                }
            });
            // A writer's own words may still be shown to them once the source moved on;
            // to others only where nobody is kept apart from them.
            let may_keep = |other: Option<u64>| own || (access.blocked.is_empty() && other == Some(viewer));
            let quote = (row.quote_text.is_some() || row.quote_source_id.is_some()).then(|| {
                let (current, source_author, available) = match row.quote_source_id {
                    None => {
                        let kept = viewer == access.post.author_id
                            || row
                                .quote_text
                                .as_deref()
                                .is_some_and(|quoted| past.iter().any(|words| quote::find(words, quoted).is_some()));
                        let author = kept.then_some(viewer);
                        (Some(post_words.clone()), author, true)
                    }
                    Some(source) => {
                        let source = u64::try_from(source)
                            .ok()
                            .filter(|source| shown(*source))
                            .and_then(|source| loaded.rows.get(&source));
                        (
                            // As the source has it: the quote was kept from there.
                            source.map(|source| source.body.clone()),
                            source.and_then(|source| source.author_id),
                            source.is_some(),
                        )
                    }
                };
                let text = row.quote_text.as_deref().filter(|_| available);
                let changed = match (text, &current) {
                    (Some(text), Some(current)) => quote::find(current, text).is_none(),
                    _ => false,
                };
                Quoted {
                    text: text
                        .filter(|_| !changed || may_keep(source_author))
                        .map(|text| without_handles(text, &hidden, &someone)),
                    changed,
                    source: row.quote_source_id,
                    available: available && text.is_some(),
                }
            });
            let to = mentioned
                .iter()
                .filter(|held| {
                    held.comment_id == row.id
                        && people.cards.contains(&held.user_id)
                        && !access.blocked.contains(&held.user_id)
                })
                .filter_map(|held| people.handles.get(&held.user_id).cloned())
                .collect();

            Some(View {
                gone: false,
                author: row
                    .author_id
                    .filter(|_| !row.anonymous)
                    .and_then(|author| people.person(author)),
                anonymous: row.anonymous,
                own,
                by_post_author: !row.anonymous && row.author_id == Some(access.post.author_id),
                body: words(row),
                source: (own && words(row) != row.body).then(|| row.body.clone()),
                hidden: put_away.contains(&row.id),
                created_at: Some(row.created_at),
                edited_at: row.edited_at,
                note: row.correction_note.clone(),
                version: row.body_version,
                private: row.visibility == POST_AUTHOR_ONLY,
                replying_to,
                to,
                quote,
                image: row.image_path.as_ref().map(|_| Picture {
                    url: format!("/comments/{}/image", row.id),
                    width: row.image_width.unwrap_or_default(),
                    height: row.image_height.unwrap_or_default(),
                    alt: row.image_alt.clone().unwrap_or_default(),
                }),
                unread: unread(viewer, row, read.get(&row.id).copied()),
                reactions: reacted.remove(&row.id),
                question: row.is_question && row.parent_id.is_none(),
                solved: row.resolved_at.is_some(),
                marks: marks
                    .iter()
                    .filter(|mark| mark.comment_id == row.id)
                    // Only solutions are shown once replaced.
                    .filter(|mark| mark.replaced_at.is_none() || mark.kind == MarkKind::Solution)
                    .map(|mark| Marked {
                        kind: mark.kind,
                        note: mark.note.clone(),
                        earlier: mark.replaced_at.is_some(),
                    })
                    .collect(),
                related: related(row.id),
                ..empty
            })
        })
        .collect())
}

/// The two writers of these replies, where both are shown under their names in one branch.
fn talkers(loaded: &Loaded, (one, other): (u64, u64)) -> Option<(u64, [u64; 2])> {
    let named = |id: u64| {
        let node = loaded.tree.nodes.get(&id).filter(|node| node.row.shown)?;
        let row = loaded.rows.get(&id).filter(|row| !row.anonymous)?;

        Some((row.root_id?, node.row.author?))
    };
    let ((root, first), (other_root, second)) = (named(one)?, named(other)?);

    (root == other_root && first != second).then_some((root, [first, second]))
}

pub async fn meta(access: &Access, wanted: Wanted) -> laravel::Result<Meta> {
    let loaded = load(access, wanted.newest_first, None).await?;
    let order = loaded.tree.reading_order();
    let listed: Vec<&Comment> = order
        .iter()
        .filter(|id| loaded.tree.nodes.get(*id).is_some_and(|node| node.row.shown))
        .filter_map(|id| loaded.rows.get(id))
        .collect();
    let read = seen(access.viewer, &order).await?;
    let author_first = listed
        .iter()
        .filter(|row| !row.anonymous && row.author_id == Some(access.post.author_id))
        .min_by_key(|row| row.id)
        .map(|row| row.id);
    let focus = wanted.focus.filter(|id| listed.iter().any(|row| row.id == *id));
    let between = match wanted.between.and_then(|pair| talkers(&loaded, pair)) {
        Some((_, ids)) => {
            let people = People::of(access.viewer, ids.to_vec()).await?;
            Some(ids.iter().filter_map(|id| people.name(*id)).collect())
        }
        None => None,
    };

    let settings = controls::settings(access.post.id).await?;
    let closed = access.closed(None).await?;
    let open_root = match (closed, settings.open_root) {
        (Some(Closed::Ended), Some(root)) if access.closed(Some(root)).await?.is_none() => Some(root),
        _ => None,
    };
    let own = access.viewer == access.post.author_id;
    let pin = CommentMark::query()
        .filter(CommentMark::post_id.eq(access.post.id))
        .filter(CommentMark::kind.eq(MarkKind::Pinned))
        .filter(col("comment_marks.replaced_at").is_null())
        .first()
        .await?;
    let pinned = match pin.and_then(|pin| listed.iter().find(|row| row.id == pin.comment_id)) {
        Some(row) => {
            let people = People::of(access.viewer, row.author_id.into_iter().collect()).await?;
            let hidden = hidden_handles(access, &[row.body.as_str()]).await?;
            Some(Related {
                id: row.id,
                name: row
                    .author_id
                    .filter(|_| !row.anonymous)
                    .and_then(|author| people.name(author)),
                excerpt: excerpt(&without_handles(
                    &row.body,
                    &hidden,
                    &lang::get!("posts.mention_someone"),
                )),
            })
        }
        None => None,
    };

    let chosen_here = follows::of(access.viewer, access.post.id).await?;
    let awaiting: Vec<&str> = listed
        .iter()
        .filter(|row| {
            !row.root_id
                .is_some_and(|root| chosen_here.get(&root).is_some_and(|choice| choice.muted))
        })
        .filter_map(|row| unread(access.viewer, row, read.get(&row.id).copied()))
        .collect();

    Ok(Meta {
        unread_new: awaiting.iter().filter(|kind| **kind == "new").count() as u64,
        returning: !read.is_empty(),
        asked: promotion::asked(access, &listed.iter().map(|row| row.id).collect::<Vec<_>>()).await?,
        follow: chosen_here.get(&follows::WHOLE_POST).copied(),
        pinned,
        editor: curation::edits(access).await?,
        total: listed.len() as u64,
        unread: awaiting.len() as u64,
        closed: closed.map(Closed::as_str),
        open_root,
        opens_at: settings.opens_at,
        closes_at: settings.closes_at,
        closing_note: settings.note.clone().filter(|_| closed == Some(Closed::Ended)),
        settings: own.then(|| Settings {
            opens_at: settings.opens_at,
            closes_at: settings.closes_at,
            note: settings.note.clone(),
            policy: settings.policy.clone(),
            open_root: settings.open_root,
            multiple: settings.multiple,
        }),
        order: if wanted.newest_first {
            "newest_first"
        } else {
            "chronological"
        },
        author_first,
        missing: wanted.focus.is_some() && focus.is_none(),
        focus,
        between,
        post_author: access.viewer == access.post.author_id,
        latest: loaded.latest,
        limit: MAX_BODY,
        keys: prefs::cached_settings(access.viewer).await?.keys,
        written: wanted.highlight.filter(|id| listed.iter().any(|row| row.id == *id)),
    })
}

async fn states(viewer: u64, roots: &[u64]) -> laravel::Result<HashMap<u64, ThreadState>> {
    Ok(ThreadState::query()
        .filter(ThreadState::user_id.eq(viewer))
        .filter(ThreadState::root_id.is_in(roots.to_vec()))
        .get()
        .await?
        .iter()
        .map(|row| (row.root_id, row.clone()))
        .collect())
}

/// Which replies of one branch go to the page.
fn chosen(tree: &Tree, root: u64, view: &str, highlight: Option<u64>) -> Vec<u64> {
    let all = tree.branch(root);
    let replies = tree.nodes.get(&root).map_or(0, |node| node.replies);
    let mut kept: HashSet<u64> = match view {
        "closed" => HashSet::from([root]),
        "open" => all.iter().take(MOST).copied().collect(),
        _ if replies <= WHOLE => all.iter().take(MOST).copied().collect(),
        _ => std::iter::once(root)
            .chain(
                tree.nodes
                    .get(&root)
                    .into_iter()
                    .flat_map(|node| node.children.iter().take(FIRST).copied()),
            )
            .collect(),
    };
    if let Some(id) = highlight {
        let path = tree.path(id);
        if path.first() == Some(&root) {
            kept.extend(path);
            kept.extend(tree.around(id, AROUND));
        }
    }

    all.into_iter().filter(|id| kept.contains(id)).collect()
}

/// The branches of one page, the one spoken in last first; or what a link or a choice of two
/// people narrows them to.
pub async fn roots(access: &Access, wanted: Wanted) -> laravel::Result<Roots> {
    let loaded = load(access, wanted.newest_first, wanted.cursor.map(|cursor| cursor.as_of)).await?;
    let viewer = access.viewer;
    let chosen_here = follows::of(viewer, access.post.id).await?;
    let single = |root: u64, nodes: Vec<View>, promotion: Option<promotion::Standing>| Roots {
        data: vec![Branch {
            id: root,
            view: "open".to_owned(),
            position: None,
            follow: chosen_here.get(&root).copied(),
            promotion,
            folded: Vec::new(),
            nodes,
        }],
        next: None,
        current: None,
    };
    if let Some((root, ids)) = wanted.between.and_then(|pair| talkers(&loaded, pair)) {
        let held: Vec<u64> = loaded
            .tree
            .branch(root)
            .into_iter()
            .filter(|id| {
                loaded
                    .rows
                    .get(id)
                    .is_some_and(|row| !row.anonymous && row.author_id.is_some_and(|author| ids.contains(&author)))
                    && loaded.tree.nodes.get(id).is_some_and(|node| node.row.shown)
            })
            .take(MOST)
            .collect();
        let mut nodes = views(access, &loaded, &held).await?;
        // What others said between them is left out: each hangs under the nearest of the two.
        let mut depths: HashMap<u64, usize> = HashMap::new();
        for node in &mut nodes {
            let above = loaded.tree.path(node.id);
            let parent = above.iter().rev().skip(1).find(|id| depths.contains_key(id)).copied();
            node.parent_id = parent;
            node.depth = parent
                .and_then(|parent| depths.get(&parent))
                .map_or(0, |depth| depth + 1);
            node.replies = 0;
            node.new_below = 0;
            depths.insert(node.id, node.depth);
        }

        return Ok(single(root, nodes, promotion::standing(access, root).await?));
    }
    if let Some(focus) = wanted.focus {
        let path = loaded.tree.path(focus);
        if let Some(root) = path.first().copied() {
            let mut kept: HashSet<u64> = path.iter().copied().collect();
            kept.extend(loaded.tree.around(focus, AROUND));
            if let Some(written) = wanted.highlight {
                kept.extend(loaded.tree.path(written));
            }
            kept.extend(loaded.tree.branch(focus).into_iter().take(MOST));
            let held: Vec<u64> = loaded
                .tree
                .branch(root)
                .into_iter()
                .filter(|id| kept.contains(id))
                .collect();

            let standing = promotion::standing(access, root).await?;

            return Ok(single(root, views(access, &loaded, &held).await?, standing));
        }
    }
    let as_of = wanted.cursor.map_or(loaded.latest, |cursor| cursor.as_of);
    let mut after: Vec<&tree::Root> = loaded
        .tree
        .roots
        .iter()
        .filter(|root| {
            wanted
                .cursor
                .is_none_or(|cursor| (root.activity, root.id) < (cursor.activity, cursor.id))
        })
        .collect();
    let more = after.len() > ROOTS_PER_PAGE;
    after.truncate(ROOTS_PER_PAGE);
    let next = after.last().filter(|_| more).map(|root| {
        Cursor {
            activity: root.activity,
            id: root.id,
            as_of,
        }
        .encode()
    });
    let mut ids: Vec<u64> = after.iter().map(|root| root.id).collect();
    // A reply just written under a branch of a later page is brought along.
    let highlighted = wanted.highlight.and_then(|id| loaded.tree.path(id).first().copied());
    if let Some(root) = highlighted.filter(|root| wanted.cursor.is_none() && !ids.contains(root)) {
        ids.insert(0, root);
    }
    let held = states(viewer, &ids).await?;
    let mut data = Vec::new();
    for root in ids {
        let state = held.get(&root);
        let follow = chosen_here.get(&root).copied();
        // A muted branch stays folded until it is opened on purpose.
        let view = match follow {
            Some(choice) if choice.muted => "closed".to_owned(),
            _ => state.map_or("auto", |state| state.view.as_str()).to_owned(),
        };
        let kept = chosen(&loaded.tree, root, &view, wanted.highlight);
        data.push(Branch {
            id: root,
            position: state
                .map(|state| state.position_comment_id)
                .filter(|place| u64::try_from(*place).is_ok_and(|place| place != root)),
            view,
            follow,
            promotion: promotion::standing(access, root).await?,
            folded: state
                .and_then(|state| state.folded.as_deref())
                .and_then(|list| serde_json::from_str(list).ok())
                .unwrap_or_default(),
            nodes: views(access, &loaded, &kept).await?,
        });
    }

    Ok(Roots {
        data,
        next,
        current: wanted.cursor.map(|cursor| cursor.encode()),
    })
}

/// Some of what is below one reply.
#[derive(Debug, Serialize)]
pub struct Below {
    pub nodes: Vec<View>,
    /// The last of them, where more follow.
    pub next: Option<u64>,
}

/// What is below one reply, for the branch that was folded: the first stretch, or the one
/// that follows the reply `after` in reading order.
pub async fn below(access: &Access, id: u64, newest_first: bool, after: Option<u64>) -> laravel::Result<Option<Below>> {
    let loaded = load(access, newest_first, None).await?;
    if !loaded.tree.nodes.contains_key(&id) {
        return Ok(None);
    }
    let all: Vec<u64> = loaded.tree.branch(id).into_iter().skip(1).collect();
    // One that is gone from the branch starts it over; the page drops what it holds already.
    let from = after
        .and_then(|after| all.iter().position(|held| *held == after))
        .map_or(0, |at| at + 1);
    let held: Vec<u64> = all.iter().skip(from).take(MOST).copied().collect();
    let next = held.last().copied().filter(|_| all.len() > from + held.len());

    Ok(Some(Below {
        nodes: views(access, &loaded, &held).await?,
        next,
    }))
}

/// The replies the reader is shown, in reading order: what is new among them.
pub(super) async fn listing(
    access: &Access,
    newest_first: bool,
) -> laravel::Result<(Vec<u64>, HashMap<u64, Comment>, HashMap<u64, i64>)> {
    let loaded = load(access, newest_first, None).await?;
    let order: Vec<u64> = loaded
        .tree
        .reading_order()
        .into_iter()
        .filter(|id| loaded.tree.nodes.get(id).is_some_and(|node| node.row.shown))
        .collect();
    let read = seen(access.viewer, &order).await?;

    Ok((order, loaded.rows, read))
}

/// Replies newer than `after` that others wrote, and whether the one being answered is still
/// there to be answered.
pub async fn since(access: &Access, after: u64, parent: Option<u64>) -> laravel::Result<(u64, bool)> {
    let (order, rows, _) = listing(access, false).await?;
    let added = order
        .iter()
        .filter(|id| **id > after)
        .filter(|id| rows.get(id).is_some_and(|row| row.author_id != Some(access.viewer)))
        .count() as u64;

    Ok((added, parent.is_none_or(|parent| order.contains(&parent))))
}
