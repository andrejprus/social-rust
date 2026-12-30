//! Rules about people and words, and who counts as work.

use laravel::lang;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domain::notifications::manage::{self, Added};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct Rule {
    #[validate(required, label = "attribute.scope")]
    scope: Option<String>,
    #[validate(required, label = "attribute.target")]
    target: Option<String>,
    #[validate(required, label = "attribute.effect")]
    effect: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Contact {
    #[validate(required, label = "attribute.contact")]
    contact: Option<u64>,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Rule>) -> laravel::Result<Redirect> {
    let added = manage::add_rule(
        user.id,
        form.scope.as_deref().unwrap_or_default(),
        form.target.as_deref().unwrap_or_default(),
        form.effect.as_deref().unwrap_or_default(),
    )
    .await?;

    match added {
        Added::Done => Ok(Redirect::back().with("status", lang::get!("notification.saved"))),
        Added::Invalid => Err(invalid("target", lang::get!("notification.bad_rule"))),
        Added::Duplicate => Err(invalid("target", lang::get!("notification.duplicate_rule"))),
        Added::TooMany => Err(invalid("target", lang::get!("notification.too_many_rules"))),
    }
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !manage::remove_rule(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("notification.saved")))
}

pub async fn store_contact(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Contact>,
) -> laravel::Result<Redirect> {
    if !manage::add_contact(user.id, form.contact.unwrap_or_default()).await? {
        return Err(invalid("contact", lang::get!("notification.bad_rule")));
    }

    Ok(Redirect::back().with("status", lang::get!("notification.saved")))
}

pub async fn destroy_contact(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
) -> laravel::Result<Redirect> {
    if !manage::remove_contact(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("notification.saved")))
}
