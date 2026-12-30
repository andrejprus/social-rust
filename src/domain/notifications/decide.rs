//! Answering a request from its card. The answer goes to the module that owns the request,
//! which asks again whether it may still be given.

use super::access::{self, Standing};
use super::inbox;
use crate::domain::follows;
use crate::domain::friends::{introductions, requests};
use crate::models::User;

#[derive(Debug, PartialEq, Eq)]
pub enum Decided {
    Done,
    NotFound,
    /// Withdrawn, expired, answered otherwise or asked anew.
    Gone,
}

pub async fn decide(user: &User, id: u64, accept: bool) -> laravel::Result<Decided> {
    let Some(row) = inbox::find(user.id, id)
        .await?
        .filter(|row| inbox::answerable(&row.kind))
    else {
        return Ok(Decided::NotFound);
    };
    let standing = access::resolve(user.id, &row).await?.and_then(|shown| shown.standing);
    let done = match standing {
        Some(Standing::Open) => match row.source_type.as_str() {
            "friend_request" if accept => requests::accept(user, row.source_id).await? == requests::Answer::Done,
            "friend_request" => requests::decline(user.id, row.source_id, false).await? == requests::Answer::Done,
            "introduction" => {
                introductions::answer(user.id, row.source_id, accept).await? == introductions::Answered::Done
            }
            "follow" if accept => follows::approve(user.id, row.source_id).await?,
            "follow" => follows::remove(user.id, row.source_id).await?,
            _ => false,
        },
        // The same button pressed twice.
        Some(Standing::Accepted) => accept,
        Some(Standing::Declined) => !accept,
        _ => false,
    };
    if !done {
        return Ok(Decided::Gone);
    }
    inbox::set_read(user.id, id, true).await?;

    Ok(Decided::Done)
}
