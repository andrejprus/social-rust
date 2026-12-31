//! Where a sign-in leads, and what the browser is given to keep.

use laravel::auth::Auth;
use laravel::cookie::Cookie;
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::domain::login::completion::{self, Completed};
use crate::domain::login::{self, DEVICE_COOKIE, Unfinished, flow};
use crate::domain::registration::receipt;
use crate::domain::sessions;
use crate::http::handlers::password_renewal;
use crate::http::handlers::verification;
use crate::models::User;

/// Where the sign-in keeps whether it asked to be remembered, until it is complete.
pub const REMEMBER_CHOICE: &str = "remember_choice";

/// Where `Authenticate` keeps the page a guest asked for.
/// The session key the framework keeps the page asked for under.
pub const INTENDED: &str = "url.intended";

pub fn device_cookie(device: String) -> Cookie {
    Cookie::new(DEVICE_COOKIE, device).forever()
}

/// Where to go after signing in: the first unfinished step, else the page asked for, else the feed.
pub async fn destination(user: &User, request: &Request) -> laravel::Result<Redirect> {
    let session = request.session()?;
    let intended = session
        .pull::<String>(INTENDED)
        .and_then(|url| login::internal_path(&url, &request.origin()));

    let step = match login::unfinished(user).await? {
        Some(Unfinished::Email) => {
            // The link that completes the step is what they came for.
            if let Some(link) = intended.as_deref().filter(|path| login::is_verification_link(path)) {
                return Ok(Redirect::to(link));
            }
            Some(redirect!(verification::notice))
        }
        Some(Unfinished::Questionnaire) => Some(Redirect::to("/onboarding")),
        None => None,
    };

    if step.is_none() && session.has(password_renewal::OFFERED) {
        if let Some(path) = intended {
            session.put(INTENDED, path);
        }
        return Ok(redirect!(password_renewal::show));
    }

    Ok(match (step, intended) {
        (Some(step), intended) => {
            if let Some(path) = intended {
                session.put(INTENDED, path);
            }
            step
        }
        (None, Some(path)) => Redirect::to(path),
        (None, None) => Redirect::to("/feed"),
    })
}

/// Signs this browser in as what was stored, and says where to go.
pub async fn enter(
    auth: &Auth<User>,
    inertia: &Inertia,
    request: &Request,
    done: Completed,
) -> laravel::Result<Redirect> {
    // Should signing in fail part way, a session without its row is not taken for a sign-in.
    request.session()?.put(sessions::UNFINISHED, true);
    auth.login(&done.user).remember(done.remember).await?;
    let session = request.session()?;
    session.put(sessions::KEY, &done.session);
    session.forget(sessions::UNFINISHED);
    session.forget(completion::PENDING);
    session.forget(REMEMBER_CHOICE);
    receipt::forget(session);
    flow::forget(session);
    // Pages another account left in this browser's history are not to be read back.
    inertia.clear_history();
    done.follow_up().await;
    let next = destination(&done.user, request).await.unwrap_or_else(|error| {
        // Signed in already: the feed sends an unfinished account on.
        tracing::warn!(%error, "the page to go to after signing in was not found");
        Redirect::to("/feed")
    });

    Ok(next.with_cookie(device_cookie(done.device)))
}
