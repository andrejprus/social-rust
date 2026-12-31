//! Where a sign-in leads, and what the browser is given to keep.

use laravel::cookie::Cookie;
use laravel::prelude::*;

use crate::domain::login::{self, DEVICE_COOKIE, Unfinished};
use crate::domain::notifications::push;
use crate::domain::sessions::{self, Origin};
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

/// Everything that follows a completed sign-in, with or without a second factor.
pub async fn complete(user: &User, request: &Request) -> laravel::Result<Redirect> {
    login::record_sign_in(user).await?;
    let device = login::record_device(user, request.cookie(DEVICE_COOKIE), request.header("user-agent")).await?;
    push::claim_device(user.id, &device).await?;
    let origin = Origin {
        device: &device,
        user_agent: request.header("user-agent").unwrap_or_default(),
        ip: request.ip(),
        // Known from the next request on, which brings the cookie.
        remembered: false,
    };
    // No choice noted, as for a challenge begun before the choice was kept, revokes nothing.
    let remember = request.session()?.pull::<bool>(REMEMBER_CHOICE).unwrap_or(true);
    let session = sessions::start(user.id, &origin, remember).await?;
    request.session()?.put(sessions::KEY, session);
    request.session()?.forget(sessions::UNFINISHED);

    Ok(destination(user, request).await?.with_cookie(device_cookie(device)))
}
