//! The sender's invitations. Every row is looked up as the reader's own, and nothing shown
//! here tells whether an address has an account.

use laravel::db::{self, Condition, col};
use laravel::http::Redirect;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::validation::{InvalidInput, Rule, Rules};
use serde::Serialize;
use serde_json::{Value, json};

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::friends::requests::NoLinks;
use crate::domain::invitations::{self, Created, delivery};
use crate::domain::registration::{VisibleText, normalize_email};
use crate::domain::accounts;
use crate::domain::posts::list::excerpt;
use crate::models::{Invitation, Post, PostStage, User};
use crate::translations;

const PER_PAGE: u64 = 20;

#[laravel::query]
#[derive(Default)]
pub struct Chosen {
    channel: Option<String>,
    term: Option<String>,
    state: Option<String>,
}

#[derive(Serialize)]
struct Filters {
    channel: String,
    term: String,
    state: String,
}

impl Chosen {
    fn filters(self) -> Filters {
        Filters {
            channel: self.channel.unwrap_or_default(),
            term: self.term.unwrap_or_default(),
            state: self.state.unwrap_or_default(),
        }
    }
}

/// A value nobody offers matches nothing.
fn matching(sender: u64, filters: &Filters) -> Condition {
    let now = laravel::now().timestamp();
    let nothing = || db::any(std::iter::empty::<Condition>());
    let used = || col("invitations.uses").ge(col("invitations.max_uses"));
    let unused = || col("invitations.uses").lt(col("invitations.max_uses"));
    let live = || col("invitations.revoked_at").is_null() & unused() & col("invitations.expires_at").gt(now);
    let draft = || col("invitations.channel").eq("email") & col("invitations.send_seq").eq(0);
    let mut wanted = col("invitations.sender_id").eq(sender);
    wanted = match filters.channel.as_str() {
        "" => wanted,
        channel if invitations::CHANNELS.contains(&channel) => wanted & col("invitations.channel").eq(channel),
        _ => wanted & nothing(),
    };
    let ends = |hours: i64| col("invitations.expires_at").le(now + hours.hours());
    wanted = match filters.term.as_str() {
        "" => wanted,
        "day" => wanted & live() & ends(24),
        "week" => wanted & live() & ends(7 * 24),
        "later" => wanted & live() & col("invitations.expires_at").gt(now + (7 * 24).hours()),
        "over" => wanted & col("invitations.expires_at").le(now),
        _ => wanted & nothing(),
    };
    let kept = || col("invitations.revoked_at").is_null() & unused();
    match filters.state.as_str() {
        "" => wanted,
        "draft" => wanted & live() & draft(),
        "waiting" => wanted & live() & (col("invitations.channel").ne("email") | col("invitations.send_seq").gt(0)),
        "used" => wanted & col("invitations.revoked_at").is_null() & used(),
        "expired" => wanted & kept() & col("invitations.expires_at").le(now),
        "revoked" => wanted & col("invitations.revoked_at").is_not_null(),
        _ => wanted & nothing(),
    }
}

/// One invitation as its sender reads it.
fn row(invitation: &Invitation) -> Value {
    json!({
        "id": invitation.id,
        "channel": invitation.channel,
        "email": invitation.recipient_email,
        "domain": invitation.domain,
        "greeting": invitation.greeting,
        "state": invitations::state(invitation),
        "uses": invitation.uses,
        "maxUses": invitation.max_uses,
        "createdAt": invitation.created_at.to_string(),
        "expiresAt": invitation.expires_at.to_string(),
        "renewalAsked": invitation.renewal_asked_at.is_some(),
    })
}

/// The sender's latest posts an invitation can lead to.
async fn targets(sender: u64) -> laravel::Result<Vec<Value>> {
    let posts = Post::query()
        .filter(Post::author_id.eq(sender))
        .filter(Post::stage.eq(PostStage::Published))
        .order_by(Post::published_at.desc())
        .limit(20)
        .get()
        .await?;
    let mut found = Vec::new();
    for post in posts.iter() {
        found.push(json!({ "id": post.public_id, "text": excerpt(&post.plain_text) }));
    }

    Ok(found)
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let filters = chosen.filters();
    let rows = Invitation::query()
        .filter(matching(user.id, &filters))
        .order_by(Invitation::created_at.desc())
        .order_by(Invitation::id.desc())
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (previous, next) = (rows.previous_page_url(), rows.next_page_url());
    let items: Vec<Value> = rows.into_items().iter().map(row).collect();
    let total = Invitation::query()
        .filter(Invitation::sender_id.eq(user.id))
        .count()
        .await?;
    let config = invitations::config();

    Ok(inertia::render(
        "Invitations/Index",
        props! {
            "invitations" => json!({ "items": items, "previous": previous, "next": next }),
            "filters" => filters,
            "total" => total,
            "totals" => invitations::totals(user.id).await?,
            "mayInvite" => accounts::may_invite(&user),
            "mail" => config.mail,
            "domainUses" => config.domain_uses,
            "validDays" => invitations::VALID_DAYS,
            "locales" => translations::locales()?,
            "targets" => targets(user.id).await?,
        },
    ))
}

pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    let count = Invitation::query()
        .filter(matching(user.id, &chosen.filters()))
        .count()
        .await?;

    Ok(Json(json!({ "count": count })))
}

#[laravel::input]
#[validate(authenticated, rules = Self::live)]
pub struct Invite {
    #[validate(required)]
    channel: String,
    #[validate(email, max_length(254), label = "attribute.email")]
    email: Option<String>,
    #[validate(max_length(120), label = "attribute.domain")]
    domain: Option<String>,
    #[validate(max_length(300), VisibleText, NoLinks, label = "attribute.greeting")]
    greeting: Option<String>,
    locale: Option<String>,
    #[validate(required)]
    valid_days: i64,
    target: Option<String>,
    max_uses: Option<i64>,
}

impl Invite {
    /// What can be judged while typing: the shape of what was typed and one's own address,
    /// never whether somebody else has an account.
    async fn live(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(rules);
        };
        let mut rules = rules;
        if self.channel == "email" {
            rules = rules.field("email", [Rule::required()]);
            if self
                .email
                .as_deref()
                .is_some_and(|email| normalize_email(email).eq_ignore_ascii_case(&user.email))
            {
                rules = rules.field("email", [Rule::custom(Refused(lang::get!("invite.yourself")))]);
            }
        }
        if self.channel == "domain" {
            rules = rules.field("domain", [Rule::required()]);
            let domain = self.domain.as_deref().unwrap_or_default().trim().to_lowercase();
            if !domain.is_empty()
                && let Some(problem) = invitations::domain_problem(&user, &domain)
            {
                rules = rules.field("domain", [Rule::custom(Refused(problem))]);
            }
        }

        Ok(rules)
    }
}

/// A rule that was decided before it runs.
struct Refused(String);

impl laravel::validation::ValidationRule for Refused {
    async fn validate(&self, field: &laravel::validation::Field<'_>) -> Result<(), laravel::validation::RuleError> {
        Err(field.reject(self.0.clone()))
    }
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Invite>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let Some(channel) = invitations::CHANNELS
        .into_iter()
        .find(|channel| *channel == form.channel)
    else {
        return Err(invalid("channel", lang::get!("invite.bad_channel")));
    };
    let config = laravel::config();
    let offered = translations::locales()?;
    let locale = form
        .locale
        .filter(|locale| offered.contains_key(locale))
        .unwrap_or_else(|| config.app.locale.clone());
    let new = invitations::New {
        channel,
        email: form.email,
        domain: form.domain,
        greeting: form.greeting.filter(|text| !text.trim().is_empty()),
        locale,
        valid_days: form.valid_days,
        target: form.target,
        max_uses: form.max_uses.unwrap_or(1),
    };

    Ok(match invitations::create(&user, new).await? {
        Created::Done(id) => Redirect::to(format!("/invitations/{id}")),
        Created::Invalid(field, message) => return Err(invalid(field, message)),
    })
}

async fn own(user: u64, id: u64) -> laravel::Result<Invitation> {
    let Some(found) = invitations::of(user, id).await? else {
        laravel::abort!(404);
    };

    Ok(found)
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Response> {
    let invitation = own(user.id, id).await?;
    let state = invitations::state(&invitation);
    let open = matches!(state, invitations::State::Draft | invitations::State::Waiting);
    let link = open.then(|| invitations::link(&invitation)).transpose()?;
    let qr = match &link {
        Some(link) => Some(
            qrcode::QrCode::new(link)
                .map_err(|error| laravel::Error::msg(error.to_string()))?
                .render::<qrcode::render::svg::Color<'_>>()
                .min_dimensions(240, 240)
                .build(),
        ),
        None => None,
    };
    let preview = match invitation.channel.as_str() {
        "email" if open => Some(delivery::preview(&invitation, &user)?),
        _ => None,
    };
    let response = inertia::render(
        "Invitations/Show",
        props! {
            "invitation" => row(&invitation),
            "senderName" => user.name.clone(),
            "link" => link,
            "qrCode" => qr,
            "preview" => preview,
            "asked" => invitation.send_seq > 0,
            "mail" => invitations::config().mail,
            "guests" => invitations::known_guests(user.id, invitation.id).await?,
        },
    )
    .into_response();

    // The page holds the link, which nothing should keep.
    Ok(response.with_header("cache-control", "private, no-store"))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Send {
    #[validate(required)]
    digest: String,
}

pub async fn send(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Send>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    own(user.id, id).await?;
    let problem = match delivery::request(&user, id, &form.digest).await? {
        delivery::Requested::Queued => {
            return Ok(Redirect::back().with("status", lang::get!("flash.invitation_queued")));
        }
        delivery::Requested::PreviewStale => "invite.preview_stale",
        delivery::Requested::Off => "invite.mail_off",
        delivery::Requested::Limit => "invite.daily_limit",
        delivery::Requested::NotSendable => "invite.not_sendable",
    };

    Err(invalid("digest", lang::get!(problem)))
}

pub async fn replace(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    own(user.id, id).await?;
    if !accounts::may_invite(&user) || !invitations::replace(user.id, id).await? {
        return Err(invalid("invitation", lang::get!("invite.not_sendable")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.invitation_replaced")))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    own(user.id, id).await?;
    invitations::revoke(user.id, id).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.invitation_revoked")))
}
