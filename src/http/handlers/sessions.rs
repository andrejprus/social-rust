use laravel::auth::Auth;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::lang;
use laravel::prelude::*;

use crate::domain::login as sign_in;
use crate::domain::sessions::{self, Reason, list};
use crate::http::handlers::auth;
use crate::http::middleware::leaving;
use crate::models::User;

pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let current = sessions::current_id(&session);
    let sessions = list::of(user.id, current.as_deref()).await?;

    Ok(inertia::render("Settings/Sessions", props! { "sessions" => sessions }))
}

/// Ends one session by its public id. Ending the one in use is logging out.
pub async fn destroy(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    session: Session,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let Some(row) = sessions::find(user.id, &id).await? else {
        laravel::abort!(404);
    };
    if sessions::current_id(&session).as_deref() == Some(id.as_str()) {
        let device = request.cookie(sign_in::DEVICE_COOKIE);
        sessions::forget_remembered(user.id, &session, device.as_deref()).await?;
        sessions::end(row.id, Reason::Logout).await?;
        if let Some(device) = device {
            crate::domain::notifications::push::detach_device(user.id, &device).await?;
        }
        auth.logout_current_device().await?;
        leaving(&session);
        inertia.clear_history();

        return Ok(redirect!(auth::show_login)
            .with_header("Clear-Site-Data", "\"cache\"")
            .into_response());
    }
    // A second press finds it ended already, and the first reason stays.
    if row.revoked_at.is_none() {
        list::end_remotely(user.id, &row, Reason::Remote).await?;
    }

    Ok(Redirect::back()
        .with("status", lang::get!("session.ended_one"))
        .into_response())
}
