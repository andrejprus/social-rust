use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::time::civil::Date;

use crate::models::{AVATAR_DISK, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required, max_length(100), label = "attribute.first_name")]
    first_name: String,
    #[validate(required, max_length(100), label = "attribute.last_name")]
    last_name: String,
    #[validate(before_today, label = "attribute.birth_date")]
    birth_date: Option<Date>,
    #[validate(one_of(["female", "male", "custom"]), label = "attribute.gender")]
    gender: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateAvatar {
    #[validate(
        required,
        image,
        mimes("jpg", "png", "webp"),
        max_kilobytes(2048),
        label = "attribute.avatar"
    )]
    avatar: UploadedFile,
}

pub async fn edit() -> Page {
    inertia::render("Settings/Profile", props! {})
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    update!(user {
        first_name: &form.first_name,
        last_name: &form.last_name,
        name: User::full_name(&form.first_name, &form.last_name),
        birth_date: form.birth_date,
        gender: form.gender.clone(),
    })
    .await?;

    Ok(Redirect::back().with("status", lang::get!("flash.profile_saved")))
}

pub async fn update_avatar(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateAvatar>,
) -> laravel::Result<Redirect> {
    let previous = user.avatar.clone();
    let path = form.avatar.store("users").disk(AVATAR_DISK).await?;

    update!(user { avatar: path }).await?;
    delete_avatar_file(previous).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.avatar_saved")))
}

pub async fn destroy_avatar(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    let previous = user.avatar.clone();

    update!(user { avatar: None }).await?;
    delete_avatar_file(previous).await?;

    Ok(Redirect::back().with("status", lang::get!("flash.avatar_removed")))
}

pub async fn delete_avatar_file(path: Option<String>) -> laravel::Result<()> {
    if let Some(path) = path {
        storage::disk(AVATAR_DISK)?.delete(&path).await?;
    }

    Ok(())
}
