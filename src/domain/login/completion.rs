//! The one way new access is given by password: a proof that passed is turned into a record of the
//! sign-in, the browser's row and a session, all stored together or not at all. Nobody is signed
//! in here; what is returned is what the caller signs in.
//!
//! A return by remember cookie does not come through here yet, and neither does anything that
//! only carries an existing session on: a changed password, a confirmed address.

use std::net::IpAddr;

use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{create, update};
use serde::{Deserialize, Serialize};

use crate::domain::handles;
use crate::domain::login::admission::{self, Scope};
use crate::domain::login::{self, LoginIdentifier};
use crate::domain::notifications::push;
use crate::domain::passwords::hashing;
use crate::domain::sessions::{self, Origin, Reason};
use crate::models::{LoginEvent, User};

/// Where the session keeps what the password step hands to the second factor.
pub const PENDING: &str = "login.pending";

/// What the password step knows that the second factor no longer sees.
#[derive(Serialize, Deserialize)]
pub struct Pending {
    pub attempt: String,
    pub identifier: Option<LoginIdentifier>,
    pub security_version: i64,
    pub remember: bool,
}

/// What has been shown, as it stood when it passed.
pub struct Proof<'a> {
    /// What the sending was given; one sign-in comes of it.
    pub attempt: &'a str,
    pub user: &'a User,
    /// What was typed, which must still name the account. None where it is no longer known.
    pub identifier: Option<&'a LoginIdentifier>,
    pub second_factor: bool,
    pub security_version: i64,
    pub remember: bool,
    /// The password in the form it should be stored in from now on.
    pub new_hash: Option<PasswordHash>,
    /// What the failures before this sign-in are forgiven up to.
    pub series_mark: Option<i64>,
    /// What the browser's device cookie holds.
    pub device: Option<String>,
    pub user_agent: Option<&'a str>,
    pub ip: IpAddr,
}

/// A sign-in that is stored.
pub struct Completed {
    /// Read after everything was written, which the session's mark of the password follows.
    pub user: User,
    /// The public id of the session's row.
    pub session: String,
    pub device: String,
    /// Whether the browser may stay signed in.
    pub remember: bool,
    mail: bool,
    rehashed: bool,
    user_agent: Option<String>,
}

impl Completed {
    /// What could not be done while the database was held. The sign-in stands whatever becomes
    /// of it.
    pub async fn follow_up(&self) {
        if self.rehashed {
            tracing::info!(user_id = self.user.id, "password hash written again");
            hashing::detach_push(self.user.id, Some(&self.device)).await;
        }
        if self.mail
            && let Err(error) = login::mail_new_device(&self.user, self.user_agent.as_deref()).await
        {
            tracing::warn!(user_id = self.user.id, %error, "a new browser was not mailed about");
        }
    }
}

/// Why a proof that passed lets nobody in.
#[derive(Debug)]
pub enum Denied {
    /// The account or what names it changed since the proof.
    Stale,
    /// Barred, or barred and let back since the proof.
    Barred,
    /// This sending has already let somebody in.
    Replayed,
}

pub async fn complete(proof: Proof<'_>) -> laravel::Result<Result<Completed, Denied>> {
    let device = login::device_id(proof.device.clone());
    let mut settled = None;
    let stored = db::transaction(async |_| {
        settled = Some(write(&proof, &device).await?);

        Ok(())
    })
    .await;
    if let Err(error) = stored {
        // An error after the commit leaves everything stored, so the sign-in goes on.
        if settled.is_none() || error.downcast_ref::<db::AfterCommitError>().is_none() {
            return Err(error);
        }
        tracing::warn!(%error, "work that follows a sign-in failed");
    }

    settled.ok_or_else(|| laravel::abort_with(500, "a sign-in was stored without a result"))
}

async fn write(proof: &Proof<'_>, device: &str) -> laravel::Result<Result<Completed, Denied>> {
    let Some(user) = User::find(proof.user.id).await? else {
        return Ok(Err(Denied::Stale));
    };
    // The proof has to be of the account as it stands now.
    let proven = user.password == proof.user.password && (proof.second_factor || user.two_factor.is_none());
    if !proven || !still_names(&user, proof.identifier).await? {
        return Ok(Err(Denied::Stale));
    }
    if user.security_version != proof.security_version {
        return Ok(Err(Denied::Barred));
    }
    let Ok(scope) = admission::admit(&user) else {
        return Ok(Err(Denied::Barred));
    };
    if LoginEvent::query()
        .filter(LoginEvent::attempt_id.eq(proof.attempt))
        .exists()
        .await?
    {
        return Ok(Err(Denied::Replayed));
    }

    let mut event = create!(LoginEvent {
        attempt_id: proof.attempt,
        user_id: user.id,
        completed_at: laravel::now().timestamp(),
        kind: "password",
        scope: scope.as_str(),
        identifier_kind: proof.identifier.map(|identifier| identifier.kind().to_owned()),
        series_mark: proof.series_mark,
    })
    .await?;
    let rehashed = match &proof.new_hash {
        Some(new) => hashing::store_upgrade(&user, new, None, Reason::StorageUpdated).await?,
        None => false,
    };
    let (browser, mail) = login::note_device(&user, device, proof.user_agent, event.id).await?;
    update!(event {
        login_device_id: Some(browser)
    })
    .await?;
    login::record_sign_in(&user).await?;
    push::claim_device(user.id, device).await?;
    // Staying signed in is for an account that has shown that the address is its own.
    let remember = proof.remember && scope == Scope::Member;
    let origin = Origin {
        device,
        user_agent: proof.user_agent.unwrap_or_default(),
        ip: proof.ip,
        // Known from the next request on, which brings the cookie.
        remembered: false,
    };
    let session = sessions::start(&user, &origin, remember, event.id, scope.as_str()).await?;

    Ok(Ok(Completed {
        user: User::find_or_fail(user.id).await?,
        session,
        device: device.to_owned(),
        remember,
        mail,
        rehashed,
        user_agent: proof.user_agent.map(str::to_owned),
    }))
}

/// An address or handle may have moved to another account while the password was checked.
async fn still_names(user: &User, identifier: Option<&LoginIdentifier>) -> laravel::Result<bool> {
    Ok(match identifier {
        None => true,
        Some(LoginIdentifier::Email(key)) => user.email_key == *key,
        Some(LoginIdentifier::Handle(key)) => handles::find_current(key)
            .await?
            .is_some_and(|profile| profile.user_id == user.id),
    })
}
