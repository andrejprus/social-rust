//! Whether an account takes part in the site right now, and how one leaves it. Everything that
//! shows one person to another asks here, so a frozen or unfinished account is shown nowhere.

use laravel::db::{self, Condition, col};

use crate::domain::feed::covers;
use crate::domain::posts::cards;
use crate::domain::shared::{self, Source};
use crate::domain::{comments, handles, media, profiles};
use crate::models::{AccountStatus, User};

pub fn is_visible(user: &User) -> bool {
    user.status == AccountStatus::Active && !user.is_frozen()
}

/// Whether the account may hand out invitations: a frozen or unfinished one issues none.
pub fn may_invite(user: &User) -> bool {
    is_visible(user) && user.email_verified_at.is_some()
}

/// The same rule for a query over `users`.
pub fn visible() -> Condition {
    col("users.status").eq("active")
        & (col("users.frozen_until").is_null() | col("users.frozen_until").le(laravel::now().timestamp()))
}

/// The stored files of an account. Read them while its rows are still there.
#[derive(Debug)]
pub(crate) struct Files {
    avatar: Option<String>,
    pictures: Vec<String>,
    /// Pictures of sets, which other people's copies may still show.
    set_pictures: Vec<String>,
}

pub(crate) async fn files_of(user: &User) -> laravel::Result<Files> {
    let mut pictures = media::files_of(user.id).await?;
    pictures.extend(cards::covers_of(user.id).await?);

    Ok(Files {
        avatar: user.avatar.clone(),
        pictures,
        set_pictures: covers::files_of(user.id).await?,
    })
}

/// What has to happen before an account's row goes, in the same transaction: its handle stays
/// reserved and its replies keep their places and lose their words.
pub(crate) async fn release(user: u64, files: &mut Files) -> laravel::Result<()> {
    handles::retire(user).await?;
    files.pictures.extend(comments::write::retire_author(user).await?);

    Ok(())
}

/// Call after the transaction that removed the account has committed.
pub(crate) async fn delete_files(files: Files) -> laravel::Result<()> {
    profiles::delete_avatar_file(files.avatar).await?;
    media::delete_files(files.pictures).await?;
    for path in files.set_pictures {
        covers::forget(Some(path)).await?;
    }

    Ok(())
}

/// Removes an account at its owner's request.
pub async fn delete(user: User) -> laravel::Result<()> {
    let mut files = files_of(&user).await?;
    db::transaction(async |_| {
        release(user.id, &mut files).await?;
        user.clone().delete().await?;

        Ok(())
    })
    .await?;
    // Sessions elsewhere find no account and are refused. Lists and numbers that held it are
    // read again.
    for source in [Source::Graph, Source::Reactions, Source::Polls] {
        shared::changed(source).await?;
    }

    delete_files(files).await
}
