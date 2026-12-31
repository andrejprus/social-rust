use laravel::cookie::Cookie;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::middleware::CHOSEN_LOCALE;
use crate::translations;

/// Nothing but the language: the form being filled in stays in the browser.
#[laravel::input]
#[validate(anyone)]
pub struct ChangeLocale {
    #[validate(required, max_length(20), label = "attribute.language")]
    locale: String,
}

pub async fn store(session: Session, Valid(form): Valid<ChangeLocale>) -> laravel::Result<Response> {
    if !translations::available(&form.locale)? {
        invalid!(locale => lang::get!("language.unavailable"));
    }
    session.put(CHOSEN_LOCALE, &form.locale);

    Ok(Redirect::back()
        .with_cookie(Cookie::new(CHOSEN_LOCALE, form.locale).forever())
        .into_response())
}
