//! Who may read a post. The one rule is `privacy::decide`; this module only builds it from
//! the post's own columns and rows, and says the same thing as a query condition for lists.
//! A list is narrowed with `readable_by` before anything is counted, sorted or paginated.

use std::collections::{BTreeMap, BTreeSet};

use laravel::db::{self, Condition, col};
use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::mentions;
use crate::domain::friends::{self, PersonSummary};
use crate::domain::privacy::reach::{Crowd, Known};
use crate::domain::privacy::scope::{self, Memberships};
use crate::domain::privacy::{self, Reason, Relation, Rule, decide, policy};
use crate::domain::shared::{self, Source};
use crate::domain::{accounts, blocking, circles};
use crate::events::PostAudienceChanged;
use crate::models::{
    Audience, ExceptionRule, MediaAsset, Post, PostAttachment, PostAudienceChange, PostAudienceList,
    PostAudienceMember, PostShareLink, PostStage, User,
};

/// The most people or circles one post names on either side.
pub const MAX_NAMED: usize = 500;

/// Who may read one post, and what may be done with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub audience: Audience,
    pub comment: Audience,
    pub include_people: Vec<u64>,
    pub exclude_people: Vec<u64>,
    pub include_circles: Vec<u64>,
    pub exclude_circles: Vec<u64>,
    pub allow_embed: bool,
    pub allow_reposts: bool,
    pub indexable: bool,
    pub in_catalog: bool,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            audience: Audience::Friends,
            comment: Audience::Friends,
            include_people: Vec::new(),
            exclude_people: Vec::new(),
            include_circles: Vec::new(),
            exclude_circles: Vec::new(),
            allow_embed: false,
            allow_reposts: false,
            indexable: false,
            in_catalog: false,
        }
    }
}

fn sorted(mut ids: Vec<u64>) -> Vec<u64> {
    ids.sort_unstable();
    ids.dedup();
    ids
}

impl Choice {
    /// Names are kept only where they can count: readers by name only for a chosen list, and
    /// switches that open something only for a post open to everyone.
    pub fn tidied(mut self) -> Self {
        if self.audience != Audience::Custom {
            self.include_people.clear();
            self.include_circles.clear();
        }
        if self.audience == Audience::OnlyMe {
            self.exclude_people.clear();
            self.exclude_circles.clear();
        }
        if self.audience != Audience::Everyone {
            self.allow_embed = false;
            self.indexable = false;
            self.in_catalog = false;
        }
        self.include_people = sorted(self.include_people);
        self.exclude_people = sorted(self.exclude_people);
        self.include_circles = sorted(self.include_circles);
        self.exclude_circles = sorted(self.exclude_circles);
        self
    }

    /// The rule this choice makes, for an author who is or is not in limited mode.
    pub fn rule(&self, limited: bool) -> Rule {
        Rule {
            audience: Some(self.audience),
            allow_members: self.include_people.clone(),
            deny_members: self.exclude_people.clone(),
            allow_lists: self.include_circles.clone(),
            deny_lists: self.exclude_circles.clone(),
            shareable: self.allow_reposts,
            limited,
            ..Rule::default()
        }
    }
}

/// Why a choice cannot be stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceError {
    /// A circle that is not the author's.
    UnknownCircle,
    /// A reader named who is not a friend of the author, or somebody to keep out whom the
    /// author may not see. Both answer as an account that does not exist.
    UnknownPerson,
    TooMany,
}

/// Checks that everything named is the author's to name. `kept` is what the post already
/// names, so that a reader who is no friend any more does not block every later change.
pub async fn check(author: u64, choice: &Choice, kept: &Choice) -> laravel::Result<Option<ChoiceError>> {
    let named = [
        &choice.include_people,
        &choice.exclude_people,
        &choice.include_circles,
        &choice.exclude_circles,
    ];
    if named.iter().any(|ids| ids.len() > MAX_NAMED) {
        return Ok(Some(ChoiceError::TooMany));
    }
    let own: Vec<u64> = circles::of(author).await?.iter().map(|circle| circle.id).collect();
    if choice
        .include_circles
        .iter()
        .chain(&choice.exclude_circles)
        .any(|circle| !own.contains(circle))
    {
        return Ok(Some(ChoiceError::UnknownCircle));
    }
    for person in &choice.include_people {
        if !kept.include_people.contains(person) && !friends::are_friends(author, *person).await? {
            return Ok(Some(ChoiceError::UnknownPerson));
        }
    }
    for person in &choice.exclude_people {
        if *person == author || (!kept.exclude_people.contains(person) && !may_name(author, *person).await?) {
            return Ok(Some(ChoiceError::UnknownPerson));
        }
    }

    Ok(None)
}

/// Whether the author may name `person` to keep them out: a friend, or somebody whose card
/// they may see. Anybody else would hand out their name to whoever guessed their number.
async fn may_name(author: u64, person: u64) -> laravel::Result<bool> {
    if friends::are_friends(author, person).await? {
        return Ok(true);
    }

    User::query()
        .filter(User::id.eq(person))
        .filter(friends::shown_to("users.id", author))
        .exists()
        .await
}

/// The members of these circles as they are now, for a post that is to keep them.
pub async fn members_today(author: u64, ids: &[u64]) -> laravel::Result<Vec<u64>> {
    let mut members = Vec::new();
    for circle in ids {
        members.extend(circles::snapshot(author, *circle).await?.unwrap_or_default());
    }

    Ok(sorted(members))
}

/// "Keep today's members": the chosen circles become the people on them now, so that later
/// changes of the circles change nothing. Refused unless every circle is the author's own.
pub async fn keep_today(author: u64, choice: &mut Choice, kept: &Choice) -> laravel::Result<Option<ChoiceError>> {
    if choice.include_circles.is_empty() || choice.audience != Audience::Custom {
        return Ok(None);
    }
    if let Some(error) = check(author, choice, kept).await? {
        return Ok(Some(error));
    }
    let members = members_today(author, &choice.include_circles).await?;
    choice.include_people.extend(members);
    choice.include_circles.clear();
    *choice = std::mem::take(choice).tidied();

    Ok(None)
}

/// Everybody the choices name, so that a picker can show and remove each of them, friends or
/// not.
pub async fn named_people(author: u64, choices: &[&Choice]) -> laravel::Result<Vec<PersonSummary>> {
    let ids: BTreeSet<u64> = choices
        .iter()
        .flat_map(|choice| choice.include_people.iter().chain(&choice.exclude_people))
        .copied()
        .collect();

    friends::summaries(author, &ids.into_iter().collect::<Vec<_>>()).await
}

/// [`default_choice`] for the composer.
pub async fn cached_default_choice(author: u64) -> laravel::Result<Choice> {
    let sources = [Source::Own(author), Source::Graph];

    shared::remember(author, "default-audience", &sources, shared::CHOICES_MINUTES, || {
        default_choice(author)
    })
    .await
}

/// What the author chose for a new post by default, with the exceptions kept there.
pub async fn default_choice(author: u64) -> laravel::Result<Choice> {
    let (view, comment) = policy::new_post_rules(author).await?;

    Ok(Choice {
        audience: view.audience.unwrap_or(Audience::OnlyMe),
        comment: comment.audience.unwrap_or(Audience::OnlyMe),
        include_people: view.allow_members,
        exclude_people: view.deny_members,
        include_circles: view.allow_lists,
        exclude_circles: view.deny_lists,
        allow_reposts: view.shareable,
        ..Choice::default()
    }
    .tidied())
}

/// The people and circles one post names.
struct Named {
    people: Vec<PostAudienceMember>,
    circles: Vec<PostAudienceList>,
}

async fn named(post: u64) -> laravel::Result<Named> {
    Ok(Named {
        people: PostAudienceMember::query()
            .filter(PostAudienceMember::post_id.eq(post))
            .order_by(PostAudienceMember::user_id)
            .get()
            .await?
            .into_iter()
            .collect(),
        circles: PostAudienceList::query()
            .filter(PostAudienceList::post_id.eq(post))
            .order_by(PostAudienceList::circle_id)
            .get()
            .await?
            .into_iter()
            .collect(),
    })
}

/// The choice as stored. An audience this version does not know reads as only the author.
pub async fn stored(post: &Post) -> laravel::Result<Choice> {
    let named = named(post.id).await?;
    let people = |rule| {
        named
            .people
            .iter()
            .filter(|row| row.rule == rule)
            .map(|row| row.user_id)
            .collect()
    };
    let lists = |rule| {
        named
            .circles
            .iter()
            .filter(|row| row.rule == rule)
            .map(|row| row.circle_id)
            .collect()
    };

    Ok(Choice {
        audience: Audience::parse(&post.audience).unwrap_or(Audience::OnlyMe),
        comment: Audience::parse(&post.comment_audience).unwrap_or(Audience::OnlyMe),
        include_people: people(ExceptionRule::Include),
        exclude_people: people(ExceptionRule::Exclude),
        include_circles: lists(ExceptionRule::Include),
        exclude_circles: lists(ExceptionRule::Exclude),
        allow_embed: post.allow_embed,
        allow_reposts: post.allow_reposts,
        indexable: post.indexable,
        in_catalog: post.in_catalog,
    })
}

async fn limited(author: u64) -> laravel::Result<bool> {
    Ok(policy::settings(author)
        .await?
        .is_some_and(|settings| settings.limited_mode))
}

/// The rule of one stored post.
pub async fn rule(post: &Post) -> laravel::Result<Rule> {
    let mut rule = stored(post).await?.rule(limited(post.author_id).await?);
    rule.audience = Audience::parse(&post.audience);

    Ok(rule)
}

/// Writes the choice onto the post and its rows. Call inside a transaction.
pub(crate) async fn store(post: &mut Post, choice: &Choice) -> laravel::Result<()> {
    let (audience, comment) = (choice.audience.as_str(), choice.comment.as_str());
    update!(post {
        audience: audience,
        comment_audience: comment,
        allow_embed: choice.allow_embed,
        allow_reposts: choice.allow_reposts,
        indexable: choice.indexable,
        in_catalog: choice.in_catalog,
    })
    .await?;
    PostAudienceMember::query()
        .filter(PostAudienceMember::post_id.eq(post.id))
        .delete()
        .await?;
    PostAudienceList::query()
        .filter(PostAudienceList::post_id.eq(post.id))
        .delete()
        .await?;
    for (ids, rule) in [
        (&choice.include_people, ExceptionRule::Include),
        (&choice.exclude_people, ExceptionRule::Exclude),
    ] {
        for user in ids {
            create!(PostAudienceMember {
                post_id: post.id,
                user_id: *user,
                rule: rule,
            })
            .await?;
        }
    }
    for (ids, rule) in [
        (&choice.include_circles, ExceptionRule::Include),
        (&choice.exclude_circles, ExceptionRule::Exclude),
    ] {
        for circle in ids {
            create!(PostAudienceList {
                post_id: post.id,
                circle_id: *circle,
                rule: rule,
            })
            .await?;
        }
    }

    Ok(())
}

/// The latest changes of who may read the post, newest first, for its author.
pub async fn changes(post: u64) -> laravel::Result<Vec<PostAudienceChange>> {
    Ok(PostAudienceChange::query()
        .filter(PostAudienceChange::post_id.eq(post))
        .order_by(PostAudienceChange::id.desc())
        .limit(20)
        .get()
        .await?
        .into_iter()
        .collect())
}

/// Whether `viewer` may read the post now. Read from the current state every time.
pub async fn can_read(post: &Post, viewer: Option<u64>) -> laravel::Result<bool> {
    // A deleted post has no address, for its author either.
    if post.stage == PostStage::Trashed {
        return Ok(false);
    }
    if viewer == Some(post.author_id) {
        return Ok(true);
    }
    if post.stage != PostStage::Published || super::expiry::ended(post) {
        return Ok(false);
    }
    let Some(author) = User::find(post.author_id).await? else {
        return Ok(false);
    };
    if !accounts::is_visible(&author) {
        return Ok(false);
    }
    let relation = privacy::relation(post.author_id, viewer).await?;

    Ok(decide(&rule(post).await?, &relation).allowed)
}

fn posts_with(table: &'static str, rule: ExceptionRule, column: &str, those: db::Builder) -> Condition {
    col("posts.id").is_in(
        db::table(table)
            .select(["post_id"])
            .filter(col(format!("{table}.rule")).eq(rule_name(rule)))
            .filter(col(format!("{table}.{column}")).is_in(those)),
    )
}

fn rule_name(rule: ExceptionRule) -> &'static str {
    match rule {
        ExceptionRule::Include => "include",
        ExceptionRule::Exclude => "exclude",
    }
}

/// The posts that name `viewer`, directly or through a circle, under `rule`.
fn naming(viewer: u64, rule: ExceptionRule) -> Condition {
    let themselves = db::table("users").select(["id"]).filter(col("users.id").eq(viewer));
    let joined = db::table("circle_members")
        .select(["circle_id"])
        .filter(col("circle_members.member_id").eq(viewer));

    posts_with("post_audience_members", rule, "user_id", themselves)
        | posts_with("post_audience_lists", rule, "circle_id", joined)
}

/// The rows of `posts` that `viewer` may read, the same answer as `can_read`.
pub fn readable_by(viewer: Option<u64>) -> Condition {
    let is = match viewer {
        Some(viewer) => Memberships {
            listed: naming(viewer, ExceptionRule::Include),
            denied: naming(viewer, ExceptionRule::Exclude),
            ..Memberships::of("posts.author_id", viewer)
        },
        // Any exclusion hides a post from signed-out visitors, or the excluded would only
        // sign out.
        None => Memberships {
            denied: col("posts.id").is_in(
                db::table("post_audience_members")
                    .select(["post_id"])
                    .filter(col("post_audience_members.rule").eq(rule_name(ExceptionRule::Exclude))),
            ) | col("posts.id").is_in(
                db::table("post_audience_lists")
                    .select(["post_id"])
                    .filter(col("post_audience_lists.rule").eq(rule_name(ExceptionRule::Exclude))),
            ),
            ..Memberships::default()
        },
    };
    let open = col("posts.expires_at").is_null() | col("posts.expires_at").gt(laravel::now().timestamp());
    let shown = col("posts.stage").eq("published")
        & open
        & scope::audience_condition("posts.author_id", "posts.audience", viewer, is);

    match viewer {
        Some(viewer) => col("posts.author_id").eq(viewer) & col("posts.stage").ne("trashed") | shown,
        None => shown,
    }
}

/// How many signed-in people a rule reaches, and whether signed-out visitors too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    pub members: u64,
    pub signed_out: bool,
}

fn guests(rule: &Rule) -> bool {
    decide(rule, &Relation::guest()).allowed
}

pub async fn reach(author: u64, rule: &Rule) -> laravel::Result<Reach> {
    let crowd = Crowd::of(rule, &Known::of(author).await?);

    Ok(Reach {
        members: crowd.count_reached(author).await?,
        signed_out: guests(rule),
    })
}

/// Whether `after` lets anybody in whom `before` kept out.
pub async fn widens(author: u64, before: &Rule, after: &Rule) -> laravel::Result<bool> {
    let known = Known::of(author).await?;
    let gained = Crowd::of(after, &known).minus(Crowd::of(before, &known));

    Ok((guests(after) && !guests(before)) || gained.count(author).await? > 0)
}

/// A value that changes when the people a choice reaches or the pictures of the post do.
pub async fn fingerprint(author: u64, choice: &Choice, media: &[u64]) -> laravel::Result<String> {
    let rule = choice.rule(limited(author).await?);
    let crowd = Crowd::of(&rule, &Known::of(author).await?);
    let mut pictures = Vec::new();
    for id in media.iter().copied().collect::<BTreeSet<_>>() {
        let asset = MediaAsset::find(id).await?;
        pictures.push(asset.map(|asset| (asset.id, asset.owner_id, asset.status)));
    }
    let seen = format!(
        "{}|{}|{crowd:?}|{}|{pictures:?}",
        choice.audience.as_str(),
        choice.comment.as_str(),
        guests(&rule),
    );

    Ok(hex(&Sha256::digest(seen.as_bytes())))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Every picture of a post must be the author's own and ready: nothing else is as open as
/// the post itself, so nothing else may be attached to it.
pub async fn attachments_reach(post: &Post) -> laravel::Result<bool> {
    let attachments = PostAttachment::query()
        .filter(PostAttachment::post_id.eq(post.id))
        .get()
        .await?;
    for attachment in attachments.iter() {
        let sufficient = MediaAsset::find(attachment.media_asset_id)
            .await?
            .is_some_and(|asset| asset.owner_id == post.author_id && asset.status == crate::models::MediaStatus::Ready);
        if !sufficient {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Whether a post that quotes another stays within the bounds of what it quotes: nobody may
/// read the quoting post who may not read the quoted one. For the reposts package.
pub async fn within_bounds(author: u64, quoting: &Rule, quoted: &Rule) -> laravel::Result<bool> {
    Ok(!widens(author, quoted, quoting).await?)
}

/// Ends every live share link of a post.
pub(crate) async fn revoke_links(post: u64) -> laravel::Result<()> {
    end_links(col("post_share_links.post_id").eq(post)).await
}

/// Ends every live share link of the author's posts, for a block: signed out, whoever was
/// blocked would otherwise read through one.
pub(crate) async fn revoke_links_of(author: u64) -> laravel::Result<()> {
    end_links(col("post_share_links.post_id").is_in(own_posts(author))).await
}

async fn end_links(which: Condition) -> laravel::Result<()> {
    let now: Timestamp = laravel::now().timestamp();
    update!(
        PostShareLink::query()
            .filter(which)
            .filter(col("post_share_links.revoked_at").is_null()) {
            revoked_at: Some(now),
        }
    )
    .await?;

    Ok(())
}

/// How a change of who may read ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Changed {
    Done,
    NotFound,
    /// Somebody would newly get access and the author has not agreed to that.
    Widens(Reach),
    Refused(ChoiceError),
    /// Changed elsewhere meanwhile.
    Stale,
}

/// The trace of a published post: its public history starts over from here.
async fn record_change(author: u64, post: u64, before: &Choice, after: &Choice) -> laravel::Result<()> {
    create!(PostAudienceChange {
        post_id: post,
        actor_id: author,
        previous: serde_json::to_string(before)?,
        current: serde_json::to_string(after)?,
    })
    .await?;
    PostAudienceChanged { post_id: post }.dispatch().await?;

    Ok(())
}

/// How open an audience setting is; only the order matters.
fn openness(audience: Audience) -> u8 {
    match audience {
        Audience::Everyone => 4,
        Audience::Members => 3,
        Audience::Friends => 2,
        Audience::Close | Audience::Custom => 1,
        Audience::OnlyMe => 0,
    }
}

/// Whether the setting itself shuts somebody out, whoever exists at the moment.
fn tightens(before: &Choice, after: &Choice) -> bool {
    let added = |old: &[u64], new: &[u64]| new.iter().any(|id| !old.contains(id));

    (before.audience != after.audience && openness(after.audience) <= openness(before.audience))
        || added(&before.exclude_people, &after.exclude_people)
        || added(&before.exclude_circles, &after.exclude_circles)
        || added(&after.include_people, &before.include_people)
        || added(&after.include_circles, &before.include_circles)
}

/// Changes who may read the author's post. For a published one this is traced, links are
/// closed if anybody loses access, and `PostAudienceChanged` tells whoever keeps a trace.
pub async fn change(
    author: u64,
    public_id: &str,
    choice: Choice,
    confirmed: bool,
    version: Option<i64>,
) -> laravel::Result<Changed> {
    let choice = choice.tidied();
    db::transaction(async |_| {
        let Some(mut post) = Post::first_where(Post::public_id.eq(public_id) & Post::author_id.eq(author)).await?
        else {
            return Ok(Changed::NotFound);
        };
        if version.is_some_and(|version| version != post.version) {
            return Ok(Changed::Stale);
        }
        let before = stored(&post).await?;
        if let Some(error) = check(author, &choice, &before).await? {
            return Ok(Changed::Refused(error));
        }
        if before == choice {
            return Ok(Changed::Done);
        }
        let limited = limited(author).await?;
        let (old, new) = (before.rule(limited), choice.rule(limited));
        // Once published, a change stays on record also while the post is put away.
        let published = post.published_at.is_some();
        // A scheduled post goes out with nobody at the screen: its widening is asked now.
        let asked = published || post.stage == PostStage::Scheduled;
        if asked && !confirmed && widens(author, &old, &new).await? {
            return Ok(Changed::Widens(reach(author, &new).await?));
        }
        // Links also end when the choice gets tighter while nobody is there to lose access yet:
        // widening again must not bring an old link back to life.
        let narrows = tightens(&before, &choice) || widens(author, &new, &old).await?;
        // Co-authors approved the post for the readers it had.
        if published && widens(author, &old, &new).await? {
            super::coauthors::reopen(post.id).await?;
        }
        store(&mut post, &choice).await?;
        mentions::consent(&post).await?;
        let next = post.version + 1;
        update!(post { version: next }).await?;
        if published {
            if narrows {
                revoke_links(post.id).await?;
            }
            record_change(author, post.id, &before, &choice).await?;
        }

        Ok(Changed::Done)
    })
    .await
}

/// What one person gets of the post and why, told to the author alone. A block against the
/// author answers as without one.
pub async fn explain(author: u64, choice: &Choice, person: u64) -> laravel::Result<(bool, Reason)> {
    let mut relation = privacy::relation(author, Some(person)).await?;
    if relation.blocked && blocking::blocked_by(author, person).await?.is_none() {
        relation.blocked = false;
    }
    let decision = decide(&choice.rule(limited(author).await?), &relation);

    Ok((decision.allowed, decision.reason))
}

/// Keeps one person out of the author's posts that keep a circle out, before they leave it.
pub(crate) async fn keep_excluded(author: u64, circle: u64, member: u64) -> laravel::Result<()> {
    for row in excluding(author, circle).await? {
        PostAudienceMember::first_or_create(
            PostAudienceMember::post_id.eq(row.post_id)
                & PostAudienceMember::user_id.eq(member)
                & col("post_audience_members.rule").eq(rule_name(ExceptionRule::Exclude)),
            create!(PostAudienceMember {
                post_id: row.post_id,
                user_id: member,
                rule: ExceptionRule::Exclude,
            }),
        )
        .await?;
    }

    Ok(())
}

fn own_posts(author: u64) -> db::Builder {
    db::table("posts")
        .select(["id"])
        .filter(col("posts.author_id").eq(author))
}

async fn naming_circle(author: u64, circle: u64) -> laravel::Result<Vec<PostAudienceList>> {
    Ok(PostAudienceList::query()
        .filter(PostAudienceList::circle_id.eq(circle))
        .filter(col("post_audience_lists.post_id").is_in(own_posts(author)))
        .get()
        .await?
        .into_iter()
        .collect())
}

async fn excluding(author: u64, circle: u64) -> laravel::Result<Vec<PostAudienceList>> {
    Ok(naming_circle(author, circle)
        .await?
        .into_iter()
        .filter(|row| row.rule == ExceptionRule::Exclude)
        .collect())
}

/// Before a circle goes: posts take `replacement` instead, or lose the permission it gave.
/// Its exclusions already stand on each member.
pub(crate) async fn on_circle_deleted(author: u64, circle: u64, replacement: Option<u64>) -> laravel::Result<()> {
    let mut posts: BTreeMap<u64, Vec<PostAudienceList>> = BTreeMap::new();
    for row in naming_circle(author, circle).await? {
        posts.entry(row.post_id).or_default().push(row);
    }
    for (post_id, rows) in posts {
        let Some(replacement) = replacement else {
            for row in rows {
                row.delete().await?;
            }
            continue;
        };
        let Some(post) = Post::find(post_id).await? else {
            continue;
        };
        let before = stored(&post).await?;
        for mut row in rows {
            let taken = PostAudienceList::query()
                .filter(PostAudienceList::post_id.eq(row.post_id))
                .filter(PostAudienceList::circle_id.eq(replacement))
                .filter(col("post_audience_lists.rule").eq(rule_name(row.rule)))
                .exists()
                .await?;
            if taken {
                row.delete().await?;
            } else {
                update!(row { circle_id: replacement }).await?;
            }
        }
        // The replacement can let more people in, like any other change of the readers.
        if post.published_at.is_some() {
            record_change(author, post.id, &before, &stored(&post).await?).await?;
        }
    }

    Ok(())
}

/// Whether any post of the author counts this circle in.
pub(crate) async fn uses_circle(author: u64, circle: u64) -> laravel::Result<bool> {
    Ok(!naming_circle(author, circle).await?.is_empty())
}
