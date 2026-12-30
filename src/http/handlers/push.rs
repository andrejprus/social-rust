//! The browsers an account is pushed to. Registrations are looked up together with their owner:
//! somebody else's is not found. No answer holds an address or a key.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::config::notifications::NotificationsConfig;
use crate::domain::login as sign_in;
use crate::domain::notifications::delivery::{self, SendTestPush};
use crate::domain::notifications::push::{self, Offered, Stored};
use crate::http::handlers::landing;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Subscription {
    #[validate(required, max_length(1000), label = "attribute.browser")]
    endpoint: Option<String>,
    #[validate(required, max_length(200), label = "attribute.browser")]
    p256dh: Option<String>,
    #[validate(required, max_length(200), label = "attribute.browser")]
    auth: Option<String>,
    device_class: Option<String>,
    browser: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Rotation {
    #[validate(required, max_length(1000), label = "attribute.browser")]
    old_endpoint: Option<String>,
    #[validate(required, max_length(1000), label = "attribute.browser")]
    endpoint: Option<String>,
    #[validate(required, max_length(200), label = "attribute.browser")]
    p256dh: Option<String>,
    #[validate(required, max_length(200), label = "attribute.browser")]
    auth: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Vibration {
    #[validate(required, label = "attribute.vibration")]
    vibration: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Trial {
    #[validate(required, label = "attribute.browser")]
    id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Receipt {
    #[validate(required, max_length(64), label = "attribute.browser")]
    receipt: Option<String>,
}

/// Nothing is registered while push is not set up.
fn offered() -> laravel::Result<()> {
    if !laravel::config().section::<NotificationsConfig>().push_offered() {
        laravel::abort!(404);
    }

    Ok(())
}

fn refused(stored: Stored, field: &str) -> laravel::Result<()> {
    let message = match stored {
        Stored::Done => return Ok(()),
        Stored::Invalid => lang::get!("push.bad_subscription"),
        Stored::TooMany => lang::get!("push.too_many"),
    };
    let mut errors = InvalidInput::new();
    errors.add(field, message);

    Err(errors.into())
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    offered()?;
    let form: Subscription = request.validate().await?;
    // The browser is remembered as signing in remembers it, so that signing out detaches it.
    let device = sign_in::trust_device(
        &user,
        request.cookie(sign_in::DEVICE_COOKIE),
        request.header("user-agent"),
    )
    .await?;
    let subscription = Offered {
        endpoint: form.endpoint.as_deref().unwrap_or_default(),
        p256dh: form.p256dh.as_deref().unwrap_or_default(),
        auth: form.auth.as_deref().unwrap_or_default(),
        device_class: form.device_class.as_deref().unwrap_or_default(),
        browser: form.browser.as_deref().unwrap_or_default(),
    };
    refused(push::subscribe(user.id, &device, subscription).await?, "endpoint")?;

    Ok(Redirect::back()
        .with("status", lang::get!("push.registered"))
        .with_cookie(landing::device_cookie(device))
        .into_response())
}

/// Asked by the service worker when the browser renews its subscription.
pub async fn rotate(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Rotation>,
) -> laravel::Result<StatusCode> {
    offered()?;
    let subscription = Offered {
        endpoint: form.endpoint.as_deref().unwrap_or_default(),
        p256dh: form.p256dh.as_deref().unwrap_or_default(),
        auth: form.auth.as_deref().unwrap_or_default(),
        device_class: push::DESKTOP,
        browser: "other",
    };
    let old = form.old_endpoint.as_deref().unwrap_or_default();
    let Some(stored) = push::rotate(user.id, old, subscription).await? else {
        laravel::abort!(404);
    };
    refused(stored, "endpoint")?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Vibration>,
) -> laravel::Result<Redirect> {
    let vibration = form.vibration.as_deref().unwrap_or_default();
    let Some(stored) = push::set_vibration(user.id, id, vibration).await? else {
        laravel::abort!(404);
    };
    refused(stored, "vibration")?;

    Ok(Redirect::back().with("status", lang::get!("notification.saved")))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !push::remove(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("push.removed")))
}

pub async fn test(Authenticated(user): Authenticated<User>, Valid(form): Valid<Trial>) -> laravel::Result<Redirect> {
    offered()?;
    let Some(subscription) = push::own(user.id, form.id.unwrap_or_default()).await? else {
        laravel::abort!(404);
    };
    SendTestPush {
        subscription_id: subscription.id,
    }
    .dispatch()
    .await?;

    Ok(Redirect::back().with("status", lang::get!("push.test_queued")))
}

/// A browser says that a push reached it.
pub async fn receipt(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Receipt>,
) -> laravel::Result<StatusCode> {
    if !delivery::confirm(user.id, form.receipt.as_deref().unwrap_or_default()).await? {
        laravel::abort!(404);
    }

    Ok(StatusCode::NO_CONTENT)
}
