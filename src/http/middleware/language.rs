use laravel::http::{Next, Request, Response, middleware};
use laravel::lang;

use crate::translations;

/// Where a visitor's own choice of language is kept, in the session and in a cookie that
/// outlives it.
pub const CHOSEN_LOCALE: &str = "locale";

/// Sets the language of this request: the visitor's choice, else what the browser asks for,
/// else the language of the application.
#[middleware]
pub async fn localize(request: Request, next: Next) -> laravel::Result<Response> {
    let chosen = request
        .session()
        .ok()
        .and_then(|session| session.get::<String>(CHOSEN_LOCALE))
        .or_else(|| request.cookie(CHOSEN_LOCALE));
    let preferred = request.header("accept-language");
    lang::set_locale(translations::negotiate(
        chosen.as_deref(),
        preferred,
        &laravel::config().app.locale,
    )?);

    Ok(next.run(request).await)
}
