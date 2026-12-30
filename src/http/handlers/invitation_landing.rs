//! What somebody holding an invitation sees, with or without an account. Opening it changes
//! nothing: mail scanners open links. Every action is a POST.

use laravel::http::Redirect;
use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::domain::invitations::{self, Accepted, Held, Refusal};
use crate::domain::{blocking, profiles};
use crate::models::{Invitation, User};

/// The invitation this visit is about, as `(id, code version)`.
const HELD: &str = "invitation";
const COUNTED: &str = "invitation_counted";
/// The invitation whose mail this visit came with, as `(id, code version)`.
const FROM_MAIL: &str = "invitation_mail";

#[laravel::query]
pub struct Opening {
    /// Only the link in the mail carries it.
    stop: Option<String>,
}

pub(super) fn in_session(session: &Session) -> Option<(u64, i64)> {
    session.get::<(u64, i64)>(HELD)
}

pub(super) fn forget(session: &Session) {
    session.forget(HELD);
}

/// The invitation of this visit, else the one the account was made with.
async fn current(session: &Session, user: Option<&User>) -> laravel::Result<Option<(u64, i64)>> {
    if let Some(held) = in_session(session) {
        return Ok(Some(held));
    }

    match user {
        Some(user) => invitations::claimed(user.id).await,
        None => Ok(None),
    }
}

/// The address in the link: it moves the code out of the address bar and the history.
pub async fn open(
    auth: laravel::auth::Auth<User>,
    session: Session,
    Params(code): Params<String>,
    Query(opening): Query<Opening>,
) -> laravel::Result<Redirect> {
    let Some(row) = invitations::find_by_code(&code).await? else {
        forget(&session);
        return Ok(redirect!(show));
    };
    session.put(HELD, (row.id, row.code_version));
    if opening.stop.as_deref() == Some(invitations::mailbox_proof(row.id, row.code_version)?.as_str()) {
        session.put(FROM_MAIL, (row.id, row.code_version));
    }
    if session.get::<u64>(COUNTED) != Some(row.id) {
        invitations::opened(row.id).await?;
        session.put(COUNTED, row.id);
    }
    // Signing in comes back here.
    if auth.user().await?.is_none() {
        session.put("url.intended", "/invitation");
    }

    Ok(redirect!(show))
}

pub async fn show(auth: laravel::auth::Auth<User>, session: Session) -> laravel::Result<Response> {
    let user = auth.user().await?;
    let asked = current(&session, user.as_ref()).await?;
    let found = match asked {
        Some((id, version)) => invitations::held(id, version).await?,
        None => Held::Gone,
    };
    let (state, mut row) = match found {
        Held::Usable(row) => ("usable", Some(row)),
        Held::Expired(row) => ("expired", Some(row)),
        Held::Gone => ("gone", None),
    };
    let mut invitation = None;
    if let Some(row) = &row {
        // Somebody the reader is kept apart from is not shown: the invitation reads as gone.
        let apart = match &user {
            Some(user) => blocking::between(user.id, row.sender_id).await?,
            None => false,
        };
        if !apart {
            invitation = Some(shown(row, user.as_ref()).await?);
        }
    }
    // Kept apart, the answer is that of an invitation that is gone, in every part.
    if invitation.is_none() {
        row = None;
    }
    // An account that has yet to finish keeps the invitation, however it came to be here.
    if state == "usable"
        && let (Some(user), Some(row)) = (&user, &row)
        && profiles::find(user.id).await?.is_none()
    {
        invitations::claim(user.id, row.id, row.code_version).await?;
    }
    let state = if invitation.is_some() { state } else { "gone" };
    let viewer = match &user {
        Some(user) => Some(json!({
            "onboarded": profiles::find(user.id).await?.is_some(),
            "refusal": match &row {
                Some(row) => invitations::refusal(user, row).await?,
                None => None,
            },
        })),
        None => None,
    };
    let response = inertia::render(
        "Invitation",
        props! {
            "state" => state,
            "invitation" => invitation,
            "viewer" => viewer,
            "renewalAsked" => row.as_ref().is_some_and(|row| row.renewal_asked_at.is_some()),
        },
    )
    .into_response();

    Ok(response
        .with_header("cache-control", "private, no-store")
        .with_header("x-robots-tag", "noindex"))
}

/// The sender's card: the name and photo they invite under, and what guests may see anyway.
async fn shown(row: &Invitation, viewer: Option<&User>) -> laravel::Result<serde_json::Value> {
    let sender = User::find_or_fail(row.sender_id).await?;
    let card = match profiles::find(sender.id).await? {
        Some(profile) => profiles::card_for(&sender, &profile, viewer.map(|user| user.id)).await?,
        None => None,
    };

    Ok(json!({
        "name": sender.name,
        "avatarUrl": card.as_ref().and_then(|card| card.avatar_url.clone()),
        "bio": card.and_then(|card| card.bio),
        "greeting": row.greeting,
        "locale": row.locale,
        "expiresAt": row.expires_at.to_string(),
        "domain": row.domain,
        "forAddress": row.recipient_email.is_some(),
        "shared": row.max_uses > 1,
    }))
}

fn invalid(message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("invitation", message);
    errors.into()
}

/// What this visit holds, for a change: only what can still be used.
async fn usable(session: &Session, user: Option<&User>) -> laravel::Result<(Box<Invitation>, i64)> {
    if let Some((id, version)) = current(session, user).await?
        && let Held::Usable(row) = invitations::held(id, version).await?
    {
        return Ok((row, version));
    }

    Err(invalid(lang::get!("invite.gone")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Acceptance {
    /// Whether the sender may learn who came.
    #[serde(default)]
    contact: bool,
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(form): Valid<Acceptance>,
) -> laravel::Result<Redirect> {
    if profiles::find(user.id).await?.is_none() {
        return Ok(Redirect::to("/onboarding"));
    }
    let (row, version) = usable(&session, Some(&user)).await?;

    match invitations::accept(&user, row.id, version, form.contact).await? {
        Accepted::Done(path) => {
            forget(&session);
            Ok(Redirect::to(path).with("status", lang::get!("flash.invitation_accepted")))
        }
        Accepted::Refused(refusal) => {
            let key = match refusal {
                Refusal::Yourself => "invite.refusal.yourself",
                Refusal::OtherAddress => "invite.refusal.other_address",
                Refusal::OtherDomain => "invite.refusal.other_domain",
                Refusal::Unverified => "invite.refusal.unverified",
                Refusal::Unavailable => "invite.gone",
            };

            Err(invalid(lang::get!(key)))
        }
    }
}

/// Refuses without a name; no account is needed.
pub async fn decline(auth: laravel::auth::Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let user = auth.user().await?;
    let (row, _) = usable(&session, user.as_ref()).await?;
    invitations::decline(&row).await?;
    forget(&session);
    if let Some(user) = user {
        invitations::forget_claim(user.id).await?;
    }

    Ok(redirect!(show).with("status", lang::get!("flash.invitation_declined")))
}

/// Stops invitation mail to the address this one was made for, then declines it.
pub async fn opt_out(auth: laravel::auth::Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let user = auth.user().await?;
    let (row, _) = usable(&session, user.as_ref()).await?;
    let Some(address) = &row.recipient_email else {
        return Err(invalid(lang::get!("invite.no_address")));
    };
    // With the mail in hand, nobody may mail this address again; else only this sender may not.
    let from_mail = session.get::<(u64, i64)>(FROM_MAIL) == Some((row.id, row.code_version));
    invitations::opt_out(address, (!from_mail).then_some(row.sender_id)).await?;
    invitations::decline(&row).await?;
    forget(&session);

    Ok(redirect!(show).with("status", lang::get!("flash.invitation_opted_out")))
}

pub async fn renewal(session: Session) -> laravel::Result<Redirect> {
    let found = match in_session(&session) {
        Some((id, version)) => invitations::held(id, version).await?,
        None => Held::Gone,
    };
    let Held::Expired(row) = found else {
        return Err(invalid(lang::get!("invite.gone")));
    };
    invitations::ask_renewal(row.id).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.invitation_renewal_asked")))
}
