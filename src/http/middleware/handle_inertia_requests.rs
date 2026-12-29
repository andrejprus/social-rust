use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::models::User;
use crate::translations;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = laravel::config();
        let locale = config.app.locale.to_string();
        let fallback = config.app.fallback_locale.to_string();

        Ok(props! {
            name => config.app.name.clone(),
            translations => translations::messages(&locale, &fallback)?,
            locale => locale,
            user => user.as_ref().map(User::profile),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
