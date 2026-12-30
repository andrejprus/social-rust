//! A code from one of the two mails of a change.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::domain::credentials::{self, Keep, Outcome};
use crate::domain::login as sign_in;
use crate::domain::sessions;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Code {
    #[validate(required, max_length(64), label = "attribute.mail_code")]
    code: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let Some(change) = credentials::find(user.id, &id).await? else {
        laravel::abort!(404);
    };
    let form: Code = request.validate().await?;
    let device = request.cookie(sign_in::DEVICE_COOKIE);
    let session = sessions::current_id(request.session()?);
    let keep = Keep {
        session: session.as_deref(),
        device: device.as_deref(),
    };

    let status = match credentials::confirm(&change, &form.code, keep).await? {
        Outcome::OldConfirmed => lang::get!("credentials.old_confirmed"),
        Outcome::Completed => lang::get!("credentials.completed"),
        Outcome::Wrong => invalid!(code => lang::get!("credentials.wrong_code")),
        Outcome::Stale => invalid!(code => lang::get!("credentials.stale_code")),
        Outcome::Closed => lang::get!("credentials.closed"),
        Outcome::Failed => lang::get!("credentials.failed"),
    };

    Ok(Redirect::back().with("status", status))
}
