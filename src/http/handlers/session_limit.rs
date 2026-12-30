use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::domain::sessions::{self, Reason, list};
use crate::http::handlers::landing;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Replace {
    /// The public id of the session given up.
    #[validate(required, max_length(64), label = "attribute.session")]
    session: String,
}

/// The choice a sign-in over the limit has to make before it goes anywhere else.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Response> {
    let current = sessions::current_id(&session);
    let waiting = match &current {
        Some(id) => sessions::find(user.id, id).await?,
        None => None,
    };
    // Room may have been made from another browser meanwhile.
    let still = match waiting {
        Some(row) => sessions::admit(user.id, row).await?,
        None => false,
    };
    if !still {
        return Ok(landing::destination(&user, &request).await?.into_response());
    }
    let others = list::of(user.id, current.as_deref())
        .await?
        .into_iter()
        .filter(|other| !other.current && other.activity != "ended")
        .collect::<Vec<_>>();

    Ok(inertia::render("Auth/SessionLimit", props! { "sessions" => others }).into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let form: Replace = request.validate().await?;
    let current = sessions::current_id(&session).unwrap_or_default();
    let Some(row) = sessions::find(user.id, &current).await?.filter(|row| row.pending) else {
        return landing::destination(&user, &request).await;
    };
    let Some(chosen) = sessions::find(user.id, &form.session)
        .await?
        .filter(|chosen| chosen.id != row.id)
    else {
        laravel::abort!(404);
    };
    // Gone already: the choice is offered again with what is left.
    if chosen.revoked_at.is_none() {
        list::end_remotely(user.id, &chosen, Reason::Replaced).await?;
    }
    if sessions::admit(user.id, row).await? {
        invalid!(session => laravel::lang::get!("session.limit.still"));
    }

    landing::destination(&user, &request).await
}
