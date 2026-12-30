//! What one reader is shown of the source of an event, asked anew every time: who did it, the
//! first words, where it leads and whether it still waits for an answer. Nothing of this is
//! stored, so a right taken back or a moved page shows at once.

use laravel::time::Timestamp;

use super::Kind;
use crate::domain::comments::{self, excerpt, without_handles};
use crate::domain::friends::{self, PersonSummary};
use crate::domain::posts::{audience, coauthors, mentions};
use crate::domain::{accounts, profiles};
use crate::models::{
    Follow, FollowStatus, FriendRequest, HandleDispute, Introduction, IntroductionStatus, Notification, Post,
    PostCoauthor, PostStage, PromotionRequest, RequestStatus, SecurityNotice, User,
};

/// Where a request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// The reader can still answer it.
    Open,
    Accepted,
    Declined,
    /// The one who asked took it back, or somebody else ended it.
    Cancelled,
    Expired,
    /// Asked again since: the newer event is the one to answer.
    Replaced,
}

pub struct Shown {
    /// The first words of it, as the reader may read them.
    pub snippet: Option<String>,
    pub url: String,
    pub standing: Option<Standing>,
}

impl Shown {
    fn at(url: impl Into<String>) -> Option<Self> {
        Some(Self {
            snippet: None,
            url: url.into(),
            standing: None,
        })
    }
}

/// The key of a friend request card: one row is asked again, so the time is part of it.
pub fn friend_request_key(row: &FriendRequest) -> String {
    format!("friend_request:{}:{}", row.id, row.sent_at.as_millisecond())
}

fn past(end: Timestamp) -> bool {
    end <= laravel::now().timestamp()
}

/// The person who caused it, as far as they are still shown to anybody.
pub async fn actor(viewer: u64, id: u64) -> laravel::Result<Option<PersonSummary>> {
    let shown = User::find(id).await?.is_some_and(|user| accounts::is_visible(&user));
    if !shown {
        return Ok(None);
    }

    friends::summary(viewer, id).await
}

async fn post(viewer: u64, kind: &str, id: u64) -> laravel::Result<Option<Shown>> {
    let Some(post) = Post::find(id).await? else {
        return Ok(None);
    };
    // A co-author is asked, and told of a withdrawal, on the screen of shared posts, which
    // shows them what they may still read.
    let shared = kind == Kind::CoauthorInvite.name() || kind == Kind::CoauthorWithdrawn.name();
    if shared {
        let signs = PostCoauthor::query()
            .filter(PostCoauthor::post_id.eq(id) & PostCoauthor::user_id.eq(viewer))
            .exists()
            .await?;

        return Ok(Shown::at("/posts/coauthoring").filter(|_| signs));
    }
    let out = matches!(post.stage, PostStage::Published | PostStage::Archived);
    let readable = post.stage != PostStage::Trashed
        && (post.author_id == viewer
            || out && audience::can_read(&post, Some(viewer)).await?
            || coauthors::can_preview(&post, Some(viewer)).await?);
    if !readable {
        return Ok(None);
    }
    let words = excerpt(&mentions::words(&post, viewer).await?);

    Ok(Some(Shown {
        snippet: (!words.is_empty()).then_some(words),
        url: format!("/posts/{}", post.public_id),
        standing: None,
    }))
}

async fn comment(viewer: u64, id: u64) -> laravel::Result<Option<Shown>> {
    let Some((access, comment)) = comments::find(viewer, id).await? else {
        return Ok(None);
    };
    let hidden = comments::hidden_handles(&access, &[comment.body.as_str()]).await?;
    let someone = laravel::lang::get!("posts.mention_someone");
    let words = excerpt(&without_handles(&comment.body, &hidden, &someone));

    Ok(Some(Shown {
        snippet: (!words.is_empty()).then_some(words),
        url: format!("/comments/{}", comment.id),
        standing: None,
    }))
}

async fn friend_request(viewer: u64, row: &Notification) -> laravel::Result<Option<Shown>> {
    let Some(request) = FriendRequest::find(row.source_id)
        .await?
        .filter(|request| request.recipient_id == viewer)
    else {
        return Ok(None);
    };
    let standing = match request.status {
        _ if friend_request_key(&request) != row.event_key => Standing::Replaced,
        RequestStatus::Pending if past(request.expires_at) => Standing::Expired,
        RequestStatus::Pending => Standing::Open,
        RequestStatus::Accepted => Standing::Accepted,
        RequestStatus::Declined => Standing::Declined,
        RequestStatus::Cancelled => Standing::Cancelled,
        RequestStatus::Expired => Standing::Expired,
    };

    Ok(Some(Shown {
        snippet: request.intro.filter(|_| standing == Standing::Open),
        url: "/friends/requests".to_owned(),
        standing: Some(standing),
    }))
}

async fn introduction(viewer: u64, id: u64) -> laravel::Result<Option<Shown>> {
    let Some(row) = Introduction::find(id)
        .await?
        .filter(|row| row.first_id == viewer || row.second_id == viewer)
    else {
        return Ok(None);
    };
    let (mine, other) = if row.first_id == viewer {
        (row.first_answer, row.second_id)
    } else {
        (row.second_answer, row.first_id)
    };
    let standing = match (mine, row.status) {
        (Some(true), _) => Standing::Accepted,
        (Some(false), _) => Standing::Declined,
        (None, IntroductionStatus::Open) if !past(row.expires_at) => Standing::Open,
        (None, IntroductionStatus::Open) => Standing::Expired,
        // The other one said no, which is never told.
        (None, _) => Standing::Cancelled,
    };

    Ok(Some(Shown {
        snippet: actor(viewer, other).await?.map(|person| person.name),
        url: "/friends".to_owned(),
        standing: Some(standing),
    }))
}

async fn follow(viewer: u64, id: u64) -> laravel::Result<Option<Shown>> {
    let Some(row) = Follow::find(id).await?.filter(|row| row.followed_id == viewer) else {
        return Ok(None);
    };
    let standing = match row.status {
        FollowStatus::Pending => Standing::Open,
        FollowStatus::Active => Standing::Accepted,
        FollowStatus::Declined => Standing::Declined,
    };

    Ok(Some(Shown {
        snippet: None,
        url: "/following?kind=requests".to_owned(),
        standing: Some(standing),
    }))
}

async fn promotion(viewer: u64, id: u64) -> laravel::Result<Option<Shown>> {
    let Some(row) = PromotionRequest::find(id)
        .await?
        .filter(|row| row.participant_id == viewer)
    else {
        return Ok(None);
    };

    comment(viewer, row.root_id).await
}

/// `None` when the source is gone or no longer the reader's to see. Then nothing of it is
/// told: neither words, nor who, nor where it was.
pub async fn resolve(viewer: u64, row: &Notification) -> laravel::Result<Option<Shown>> {
    let id = row.source_id;

    Ok(match row.source_type.as_str() {
        "security_notice" => SecurityNotice::find(id)
            .await?
            .filter(|notice| notice.user_id == viewer)
            .and_then(|_| Shown::at("/settings/security")),
        "account" => Shown::at("/settings/security").filter(|_| id == viewer),
        "handle_dispute" => HandleDispute::find(id)
            .await?
            .filter(|dispute| dispute.user_id == viewer)
            .and_then(|dispute| {
                Shown::at("/settings/name").map(|shown| Shown {
                    snippet: Some(format!("@{}", dispute.handle)),
                    ..shown
                })
            }),
        "person" => match actor(viewer, id).await? {
            Some(person) if profiles::find(person.id).await?.is_some() => Shown::at(format!("/profiles/{}", person.id)),
            _ => None,
        },
        "friend_request" => friend_request(viewer, row).await?,
        "introduction" => introduction(viewer, id).await?,
        "follow" => follow(viewer, id).await?,
        "post" => post(viewer, &row.kind, id).await?,
        "comment" => comment(viewer, id).await?,
        "promotion" => promotion(viewer, id).await?,
        _ => None,
    })
}
