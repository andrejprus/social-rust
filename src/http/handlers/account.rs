use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use laravel::{db, lang};

use crate::domain::comments;
use crate::domain::email_verification;
use crate::domain::handles;
use crate::domain::media;
use crate::domain::passwords::{self, NewPassword, POLICY};
use crate::domain::posts::cards;
use crate::domain::registration::normalize_email;
use crate::domain::security;
use crate::domain::shared::{self, Source};
use crate::http::handlers::profile::delete_avatar_file;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateEmail {
    #[validate(
        required,
        email,
        max_length(255),
        unique(User::email, ignore = user),
        label = "attribute.email"
    )]
    email: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password, label = "attribute.current_password")]
    current_password: Password,
    #[validate(required, NewPassword, label = "attribute.new_password")]
    password: Password,
    #[validate(required, same(password), label = "attribute.password_confirmation")]
    password_confirmation: Password,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CurrentPassword {
    #[validate(required, current_password, label = "attribute.password")]
    password: Password,
}

pub async fn security(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let notices = security::recent(user.id).await?;

    Ok(inertia::render(
        "Settings/Security",
        props! { "passwordPolicy" => POLICY, "notices" => notices },
    ))
}

pub async fn update_email(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateEmail>,
) -> laravel::Result<Redirect> {
    let email = normalize_email(&form.email);
    if email == user.email {
        return Ok(Redirect::back());
    }

    // The address is taken under another spelling of its domain.
    match email_verification::change_address(&mut user, &email).await {
        Err(error) if db::is_unique_violation(&error) => {
            let mut errors = InvalidInput::new();
            errors.add("email", lang::get!("validation_rule.email_taken"));
            return Err(errors.into());
        }
        other => other?,
    }

    Ok(Redirect::back().with("status", lang::get!("flash.email_changed")))
}

pub async fn update_password(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdatePassword>,
) -> laravel::Result<Redirect> {
    if passwords::matches_account(form.password.as_str(), &user).await? {
        invalid!(password => lang::get!("password.same_as_login"));
    }

    auth.update_password(&form.password).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.password_updated")))
}

pub async fn logout_other_sessions(auth: Auth<User>, Valid(form): Valid<CurrentPassword>) -> laravel::Result<Redirect> {
    auth.logout_other_devices(&form.password).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.other_sessions_logged_out")))
}

pub async fn confirm_deletion() -> Page {
    inertia::render("Settings/DeleteAccount", props! {})
}

pub async fn destroy(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    _form: Valid<CurrentPassword>,
) -> laravel::Result<Redirect> {
    let id = user.id;
    let avatar = user.avatar.clone();
    // Read before the rows go with the account.
    let mut pictures = media::files_of(id).await?;
    pictures.extend(cards::covers_of(id).await?);

    auth.logout().await?;
    // The handle stays reserved after the account is gone.
    let replies = laravel::db::transaction(async |_| {
        handles::retire(id).await?;
        // Their replies keep their places and lose their words.
        let files = comments::write::retire_author(id).await?;
        user.clone().delete().await?;

        Ok(files)
    })
    .await?;
    pictures.extend(replies);
    // Sessions elsewhere find no account and are refused. Lists and numbers that held it are
    // read again.
    for source in [Source::Graph, Source::Reactions, Source::Polls] {
        shared::changed(source).await?;
    }
    delete_avatar_file(avatar).await?;
    media::delete_files(pictures).await?;
    inertia.clear_history();

    Ok(Redirect::to("/").with("status", lang::get!("flash.account_deleted")))
}
