//! Answering a request from its card.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::email_verification::ensure_can_publish;
use crate::domain::notifications::decide::{self, Decided};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Decision {
    /// `accept` or `decline`.
    #[validate(required, label = "attribute.decision")]
    decision: Option<String>,
}

fn invalid(message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add("decision", message);
    errors.into()
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Decision>,
) -> laravel::Result<Redirect> {
    let accept = match form.decision.as_deref() {
        Some("accept") => true,
        Some("decline") => false,
        _ => return Err(invalid(lang::get!("notification.bad_decision"))),
    };
    if accept {
        ensure_can_publish(&user)?;
    }

    match decide::decide(&user, id, accept).await? {
        Decided::Done => Ok(Redirect::back().with("status", lang::get!("notification.answered"))),
        Decided::NotFound => laravel::abort!(404),
        Decided::Gone => Err(invalid(lang::get!("notification.gone"))),
    }
}
