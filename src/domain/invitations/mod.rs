//! Invitations. A code is derived from the application key, the invitation and its version, so
//! the database holds nothing that opens one. The sender is told the same whether or not an
//! address belongs to an account: everything that would tell is decided by the queued job.

pub mod delivery;

use hmac::{Hmac, KeyInit, Mac};
use laravel::db::{self, Condition, col};
use laravel::lang;
use laravel::model::{create, update};
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::config::invitations::InvitationsConfig;
use crate::domain::friends::{self, requests};
use crate::domain::posts::{self, audience, view};
use crate::domain::registration::normalize_email;
use crate::domain::{accounts, blocking, navigation, profiles};
use crate::models::{Invitation, InvitationClaim, InvitationOptOut, InvitationUse, Post, PostStage, User};

/// How long a code may stay valid.
pub const VALID_DAYS: [i64; 3] = [1, 7, 30];
pub const CHANNELS: [&str; 3] = ["email", "link", "domain"];
pub const GREETING_LENGTH: usize = 300;
/// Days an ended invitation, with the address it was for, is kept.
pub const KEPT_DAYS: i64 = 30;
/// A count of opened links is told only from this many mailed invitations on: fewer would name
/// who opened.
pub const COUNTED_FROM: u64 = 5;
/// Domains anybody can have an address at are nobody's company.
const PUBLIC_DOMAINS: [&str; 10] = [
    "gmail.com",
    "googlemail.com",
    "outlook.com",
    "hotmail.com",
    "live.com",
    "yahoo.com",
    "icloud.com",
    "proton.me",
    "protonmail.com",
    "mail.ru",
];
const CODE_LENGTH: usize = 40;

fn now() -> Timestamp {
    laravel::now().timestamp()
}

pub fn config() -> InvitationsConfig {
    laravel::config().section::<InvitationsConfig>().clone()
}

/// A value nobody can guess or recompute without the application key.
fn keyed(text: &str) -> laravel::Result<String> {
    let key = laravel::config().app.key.clone();
    let Some(key) = key.filter(|key| !key.is_empty()) else {
        laravel::abort!(500);
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key.as_bytes()) else {
        laravel::abort!(500);
    };
    mac.update(text.as_bytes());

    Ok(audience::hex(&mac.finalize().into_bytes()))
}

pub fn code_of(id: u64, version: i64) -> laravel::Result<String> {
    let mut code = keyed(&format!("invitation:{id}:{version}"))?;
    code.truncate(CODE_LENGTH);

    Ok(code)
}

pub fn hash_of(code: &str) -> String {
    audience::hex(&Sha256::digest(code.as_bytes()))
}

/// Of one sender's mail where one is named, else of everybody's.
fn address_hash(email: &str, sender: Option<u64>) -> laravel::Result<String> {
    let email = email.trim().to_lowercase();

    keyed(&match sender {
        Some(sender) => format!("invitation-opt-out:{sender}:{email}"),
        None => format!("invitation-opt-out:{email}"),
    })
}

/// What only the mail carries: whoever holds it reads the mailbox, so may stop all mail to it.
/// The sender holds the link and never this.
pub fn mailbox_proof(id: u64, version: i64) -> laravel::Result<String> {
    let mut proof = keyed(&format!("invitation-mailbox:{id}:{version}"))?;
    proof.truncate(CODE_LENGTH);

    Ok(proof)
}

/// The address of the page a code opens, on the configured origin.
pub fn link(invitation: &Invitation) -> laravel::Result<String> {
    let origin = laravel::config().app.url.clone();

    Ok(format!(
        "{origin}/invite/{}",
        code_of(invitation.id, invitation.code_version)?
    ))
}

fn domain_of(email: &str) -> &str {
    email.rsplit_once('@').map_or("", |(_, domain)| domain)
}

/// Why `domain` cannot be the domain of a company code of this sender.
pub fn domain_problem(sender: &User, domain: &str) -> Option<String> {
    let well_formed = domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if !well_formed {
        return Some(lang::get!("invite.domain_invalid"));
    }
    if PUBLIC_DOMAINS.contains(&domain) {
        return Some(lang::get!("invite.domain_public"));
    }
    // Only somebody whose own address was confirmed there may invite that company.
    if sender.email_verified_at.is_none() || !domain_of(&sender.email).eq_ignore_ascii_case(domain) {
        return Some(lang::get!("invite.domain_not_yours"));
    }

    None
}

pub struct New {
    pub channel: &'static str,
    pub email: Option<String>,
    pub domain: Option<String>,
    pub greeting: Option<String>,
    pub locale: String,
    pub valid_days: i64,
    /// The public id of one of the sender's published posts.
    pub target: Option<String>,
    pub max_uses: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Created {
    Done(u64),
    /// A field and the key of what is wrong with it.
    Invalid(&'static str, String),
}

/// Rows of `sender` that can still be used.
fn open(sender: u64) -> Condition {
    col("invitations.sender_id").eq(sender)
        & col("invitations.revoked_at").is_null()
        & col("invitations.expires_at").gt(now())
        & col("invitations.uses").lt(col("invitations.max_uses"))
}

pub async fn create(sender: &User, new: New) -> laravel::Result<Created> {
    if !accounts::may_invite(sender) {
        return Ok(Created::Invalid("channel", lang::get!("invite.not_allowed")));
    }
    let days = if VALID_DAYS.contains(&new.valid_days) {
        new.valid_days
    } else {
        return Ok(Created::Invalid("valid_days", lang::get!("invite.bad_term")));
    };
    let email = match new.channel {
        "email" => {
            let email = normalize_email(new.email.as_deref().unwrap_or_default());
            if email.eq_ignore_ascii_case(&sender.email) {
                return Ok(Created::Invalid("email", lang::get!("invite.yourself")));
            }
            Some(email)
        }
        _ => None,
    };
    let domain = match new.channel {
        "domain" => {
            let domain = new.domain.unwrap_or_default().trim().to_lowercase();
            if let Some(problem) = domain_problem(sender, &domain) {
                return Ok(Created::Invalid("domain", problem));
            }
            Some(domain)
        }
        _ => None,
    };
    let target = match new.target.as_deref().filter(|id| !id.is_empty()) {
        Some(id) => match posts::find(id).await?.filter(|post| post.author_id == sender.id) {
            Some(post) if post.stage == PostStage::Published => Some(post.id),
            _ => return Ok(Created::Invalid("target", lang::get!("invite.bad_target"))),
        },
        None => None,
    };
    let config = config();
    let max_uses = match new.channel {
        "domain" => new.max_uses.clamp(1, config.domain_uses),
        _ => 1,
    };

    db::transaction(async |_| {
        // One open invitation per address: asking again leads to the one there is.
        if let Some(email) = &email
            && let Some(existing) = Invitation::query()
                .filter(open(sender.id))
                .filter(Invitation::recipient_email.eq(Some(email.clone())))
                .first()
                .await?
        {
            return Ok(Created::Done(existing.id));
        }
        if Invitation::query().filter(open(sender.id)).count().await? >= config.open_limit {
            return Ok(Created::Invalid("channel", lang::get!("invite.too_many_open")));
        }
        let mut row = create!(Invitation {
            sender_id: sender.id,
            channel: new.channel,
            recipient_email: email.clone(),
            domain: domain.clone(),
            locale: new.locale.clone(),
            greeting: new.greeting.clone(),
            target_post_id: target,
            // Replaced right below, once the id is known.
            code_hash: laravel::str::random(64),
            code_version: 1,
            max_uses: max_uses,
            valid_days: days,
            expires_at: now() + (days * 24).hours(),
        })
        .await?;
        let code = hash_of(&code_of(row.id, 1)?);
        update!(row { code_hash: code }).await?;

        Ok(Created::Done(row.id))
    })
    .await
}

/// The sender's own row; anybody else's is as if it did not exist.
pub async fn of(sender: u64, id: u64) -> laravel::Result<Option<Invitation>> {
    Invitation::query()
        .filter(Invitation::id.eq(id))
        .filter(Invitation::sender_id.eq(sender))
        .first()
        .await
}

/// What the sender is told of one invitation. A decline, an opt-out, a block and a mail that
/// was held back all read as waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// By mail, and the mail has not been asked for.
    Draft,
    Waiting,
    Used,
    Expired,
    Revoked,
}

pub fn state(row: &Invitation) -> State {
    if row.revoked_at.is_some() {
        State::Revoked
    } else if row.uses >= row.max_uses {
        State::Used
    } else if row.expires_at <= now() {
        State::Expired
    } else if row.channel == "email" && row.send_seq == 0 {
        State::Draft
    } else {
        State::Waiting
    }
}

pub async fn revoke(sender: u64, id: u64) -> laravel::Result<bool> {
    let changed = update!(
        Invitation::query()
            .filter(Invitation::id.eq(id) & Invitation::sender_id.eq(sender))
            .filter(Invitation::revoked_at.is_null()) {
            revoked_at: Some(now()),
        }
    )
    .await?;

    Ok(changed > 0)
}

/// A new code with a new term. The previous code stops at once; how often the invitation has
/// been used stays.
pub async fn replace(sender: u64, id: u64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(mut row) = of(sender, id).await? else {
            return Ok(false);
        };
        if row.revoked_at.is_some() || row.uses >= row.max_uses {
            return Ok(false);
        }
        let version = row.code_version + 1;
        let code = hash_of(&code_of(row.id, version)?);
        let expires = now() + (row.valid_days * 24).hours();
        update!(row {
            code_version: version,
            code_hash: code,
            expires_at: expires,
            sent_at: None::<Timestamp>,
            reminded_at: None::<Timestamp>,
            renewal_asked_at: None::<Timestamp>,
        })
        .await?;

        Ok(true)
    })
    .await
}

/// The invitation a code opens, whatever its state.
pub async fn find_by_code(code: &str) -> laravel::Result<Option<Invitation>> {
    if code.len() != CODE_LENGTH {
        return Ok(None);
    }

    Invitation::first_where(Invitation::code_hash.eq(hash_of(code))).await
}

/// The invitation as whoever holds its code of `version` meets it.
#[derive(Debug)]
pub enum Held {
    Usable(Box<Invitation>),
    /// Ran out; a new one can be asked for.
    Expired(Box<Invitation>),
    /// Revoked, replaced, used up, declined, or from an account that is no longer shown.
    Gone,
}

pub async fn held(id: u64, version: i64) -> laravel::Result<Held> {
    let Some(row) = Invitation::find(id).await? else {
        return Ok(Held::Gone);
    };
    let sender_shown = User::find(row.sender_id)
        .await?
        .is_some_and(|sender| accounts::is_visible(&sender));
    if !sender_shown
        || row.code_version != version
        || row.revoked_at.is_some()
        || row.declined_version == version
        || row.uses >= row.max_uses
    {
        return Ok(Held::Gone);
    }
    if row.expires_at <= now() {
        return Ok(Held::Expired(Box::new(row)));
    }

    Ok(Held::Usable(Box::new(row)))
}

/// Counts one visit, without saying whose.
pub async fn opened(id: u64) -> laravel::Result<()> {
    Invitation::query()
        .filter(Invitation::id.eq(id))
        .increment(Invitation::opens, 1)
        .await?;

    Ok(())
}

/// The invited person asks for a new code of one that ran out.
pub async fn ask_renewal(id: u64) -> laravel::Result<()> {
    update!(
        Invitation::query()
            .filter(Invitation::id.eq(id))
            .filter(Invitation::renewal_asked_at.is_null()) {
            renewal_asked_at: Some(now()),
        }
    )
    .await?;

    Ok(())
}

/// Refuses an invitation without a name and without an account. A code that several people
/// share is only forgotten by whoever declines it.
pub async fn decline(row: &Invitation) -> laravel::Result<()> {
    if row.max_uses > 1 {
        return Ok(());
    }
    update!(
        Invitation::query().filter(Invitation::id.eq(row.id)) {
            declined_version: row.code_version,
        }
    )
    .await?;

    Ok(())
}

/// No further invitation mail to this address: from one sender, or from anybody where the
/// request came with the mail itself.
pub async fn opt_out(email: &str, sender: Option<u64>) -> laravel::Result<()> {
    let address_hash = address_hash(email, sender)?;
    let stored = create!(InvitationOptOut {
        address_hash: address_hash
    })
    .await;

    match stored {
        Err(error) if !db::is_unique_violation(&error) => Err(error),
        _ => Ok(()),
    }
}

/// Whether this address wants no invitation mail of `sender`.
pub async fn opted_out(email: &str, sender: u64) -> laravel::Result<bool> {
    let hashes = [address_hash(email, None)?, address_hash(email, Some(sender))?];

    InvitationOptOut::query()
        .filter(InvitationOptOut::address_hash.is_in(hashes))
        .exists()
        .await
}

/// Keeps the invitation a new account came with, until it is answered.
pub async fn claim(user: u64, invitation: u64, version: i64) -> laravel::Result<()> {
    if !matches!(held(invitation, version).await?, Held::Usable(_)) {
        return Ok(());
    }
    db::transaction(async |_| {
        InvitationClaim::query()
            .filter(InvitationClaim::user_id.eq(user))
            .delete()
            .await?;
        create!(InvitationClaim {
            user_id: user,
            invitation_id: invitation,
            code_version: version,
        })
        .await?;

        Ok(())
    })
    .await
}

/// The invitation waiting for this account, if it still can be answered.
pub async fn claimed(user: u64) -> laravel::Result<Option<(u64, i64)>> {
    let Some(claim) = InvitationClaim::first_where(InvitationClaim::user_id.eq(user)).await? else {
        return Ok(None);
    };

    Ok(
        matches!(held(claim.invitation_id, claim.code_version).await?, Held::Usable(_))
            .then_some((claim.invitation_id, claim.code_version)),
    )
}

pub async fn forget_claim(user: u64) -> laravel::Result<()> {
    InvitationClaim::query()
        .filter(InvitationClaim::user_id.eq(user))
        .delete()
        .await?;

    Ok(())
}

/// Why this account may not use this invitation; `None` where it may.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    Yourself,
    OtherAddress,
    OtherDomain,
    Unverified,
    /// Gone, or a block stands between the two: the two are not told apart.
    Unavailable,
}

pub async fn refusal(user: &User, row: &Invitation) -> laravel::Result<Option<Refusal>> {
    if user.id == row.sender_id {
        return Ok(Some(Refusal::Yourself));
    }
    if blocking::between(user.id, row.sender_id).await? {
        return Ok(Some(Refusal::Unavailable));
    }
    if user.email_verified_at.is_none() {
        return Ok(Some(Refusal::Unverified));
    }
    if let Some(email) = &row.recipient_email
        && !email.eq_ignore_ascii_case(&user.email)
    {
        return Ok(Some(Refusal::OtherAddress));
    }
    if let Some(domain) = &row.domain
        && !domain_of(&user.email).eq_ignore_ascii_case(domain)
    {
        return Ok(Some(Refusal::OtherDomain));
    }

    Ok(None)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Accepted {
    /// With where to go now.
    Done(String),
    Refused(Refusal),
}

/// Uses one place of an invitation. Everything is checked again inside the transaction that
/// takes the place, and repeating it takes none.
pub async fn accept(user: &User, id: u64, version: i64, consent: bool) -> laravel::Result<Accepted> {
    let outcome = db::transaction(async |_| {
        let again = InvitationUse::query()
            .filter(InvitationUse::invitation_id.eq(id) & InvitationUse::user_id.eq(user.id))
            .first()
            .await?;
        if again.is_some() {
            return Ok(Ok(None));
        }
        let Held::Usable(row) = held(id, version).await? else {
            return Ok(Err(Refusal::Unavailable));
        };
        if let Some(refused) = refusal(user, &row).await? {
            return Ok(Err(refused));
        }
        let taken = Invitation::query()
            .filter(Invitation::id.eq(id) & Invitation::code_version.eq(version))
            .filter(Invitation::revoked_at.is_null() & Invitation::expires_at.gt(now()))
            .filter(col("invitations.uses").lt(col("invitations.max_uses")))
            .increment(Invitation::uses, 1)
            .await?;
        if taken != 1 {
            return Ok(Err(Refusal::Unavailable));
        }
        create!(InvitationUse {
            invitation_id: id,
            user_id: user.id,
            contact_consent: consent,
        })
        .await?;
        forget_claim(user.id).await?;

        Ok(Ok(Some(*row)))
    })
    .await?;

    let row = match outcome {
        Ok(Some(row)) => row,
        Ok(None) => {
            forget_claim(user.id).await?;
            let Some(row) = Invitation::find(id).await? else {
                return Ok(Accepted::Refused(Refusal::Unavailable));
            };
            return Ok(Accepted::Done(target(user.id, &row).await?));
        }
        Err(refused) => return Ok(Accepted::Refused(refused)),
    };
    // Only with their agreement does the sender learn who came: a friend request says it.
    if consent && navigation::enabled("friends") && profiles::find(user.id).await?.is_some() {
        requests::send(user, row.sender_id, None).await?;
    }

    Ok(Accepted::Done(target(user.id, &row).await?))
}

/// Where the invitation was leading, built here from ids, so that it is always a page of this
/// site; each of them asks its own permission.
pub async fn target(user: u64, row: &Invitation) -> laravel::Result<String> {
    if let Some(post) = row.target_post_id
        && let Some(post) = Post::find(post).await?
        && view::may_open(&post, Some(user)).await?
    {
        return Ok(format!("/posts/{}", post.public_id));
    }

    Ok(match profiles::find(row.sender_id).await? {
        Some(profile)
            if profiles::card_for(&User::find_or_fail(row.sender_id).await?, &profile, Some(user))
                .await?
                .is_some() =>
        {
            format!("/u/{}", profile.handle)
        }
        _ => "/feed".to_owned(),
    })
}

/// Internal ties a block ends. The sender's list is left as it is: a change there would tell
/// that the address has an account.
pub(crate) async fn sever(one: u64, other: u64) -> laravel::Result<()> {
    for (user, sender) in [(one, other), (other, one)] {
        InvitationClaim::query()
            .filter(InvitationClaim::user_id.eq(user))
            .filter(
                col("invitation_claims.invitation_id").is_in(
                    db::table("invitations")
                        .select(["id"])
                        .filter(col("invitations.sender_id").eq(sender)),
                ),
            )
            .delete()
            .await?;
    }

    Ok(())
}

/// Drops invitations that ended long ago, with the addresses in them.
pub async fn prune() -> laravel::Result<u64> {
    let cutoff = now() - (KEPT_DAYS * 24).hours();

    Invitation::query()
        .filter(Invitation::expires_at.lt(cutoff) | Invitation::revoked_at.lt(Some(cutoff)))
        .delete()
        .await
}

/// Counts over all of one's mailed invitations, never of one; none while they are too few to
/// hide who did what.
#[derive(Debug, Serialize)]
pub struct Totals {
    pub invitations: u64,
    pub opens: i64,
    pub accepted: i64,
}

pub async fn totals(sender: u64) -> laravel::Result<Option<Totals>> {
    let rows = Invitation::query()
        .filter(Invitation::sender_id.eq(sender))
        .get()
        .await?;
    let invitations = rows.len() as u64;
    if invitations < COUNTED_FROM {
        return Ok(None);
    }

    Ok(Some(Totals {
        invitations,
        opens: rows.iter().map(|row| row.opens).sum(),
        accepted: rows.iter().map(|row| row.uses).sum(),
    }))
}

/// Those who used one invitation and agreed to be named to its sender.
pub async fn known_guests(sender: u64, id: u64) -> laravel::Result<Vec<friends::PersonSummary>> {
    let uses = InvitationUse::query()
        .filter(InvitationUse::invitation_id.eq(id) & InvitationUse::contact_consent.eq(true))
        .get()
        .await?;
    let ids: Vec<u64> = uses.iter().map(|row| row.user_id).collect();

    friends::summaries(sender, &ids).await
}
