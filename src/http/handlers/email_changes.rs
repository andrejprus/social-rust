//! A change of address in progress: asking for its code again, and giving it up.

use laravel::lang;
use laravel::prelude::*;

use crate::domain::credentials;
use crate::models::{AccountChange, User};

async fn owned(user: &User, id: &str) -> laravel::Result<AccountChange> {
    let Some(change) = credentials::find(user.id, id).await? else {
        laravel::abort!(404);
    };

    Ok(change)
}

/// The answer is the same whether or not a mail can go to the address.
pub async fn resend(Authenticated(user): Authenticated<User>, Params(id): Params<String>) -> laravel::Result<Redirect> {
    credentials::resend(&owned(&user, &id).await?).await?;

    Ok(Redirect::back().with("status", lang::get!("credentials.code_resent")))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    let change = owned(&user, &id).await?;
    if credentials::is_open(&change) {
        credentials::cancel_open(user.id).await?;
    }

    Ok(Redirect::back().with("status", lang::get!("credentials.cancelled")))
}
