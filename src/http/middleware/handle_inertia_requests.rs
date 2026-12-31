use ::inertia::ssr::HttpGateway;
use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::config::ssr::SsrConfig;
use crate::domain::notifications::inbox;
use crate::domain::{media, navigation, passwords, profiles, reactions};
use crate::models::User;
use crate::translations;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = laravel::config();
        let locale = laravel::lang::locale();
        let fallback = config.app.fallback_locale.to_string();
        let account = match &user {
            Some(user) => Some(profiles::account(user).await?),
            None => None,
        };

        let revision = translations::revision(&locale, &fallback);
        let strings = {
            let (locale, fallback) = (locale.clone(), fallback.clone());
            // By far the largest shared prop, so a browser receives it once per language file.
            inertia::once(async move || translations::messages(&locale, &fallback)).once_as(revision)
        };

        // The drawings of made signs: what a post offers and was given only names them.
        let signs = match &account {
            Some(_) => reactions::offer::catalogue().await?,
            None => Default::default(),
        };
        let drawn = media::content_hash(serde_json::to_string(&signs)?.as_bytes());
        let signs = inertia::once(async move || signs).once_as(format!("reaction-signs:{locale}:{drawn}"));

        // The number on the bell, for those who have one.
        let bell = match (&account, navigation::Access::of(account.as_ref())) {
            (Some(account), navigation::Access::Member) => Some(json!({ "unread": inbox::unread(account.id).await? })),
            _ => None,
        };

        Ok(props! {
            notifications => bell,
            "reactionSigns" => signs,
            name => config.app.name.clone(),
            "passwordReveal" => passwords::reveal_seconds(),
            translations => strings,
            direction => translations::direction(&locale),
            locales => translations::locales()?,
            locale => locale,
            navigation => navigation::build(account.as_ref()).await?,
            user => account,
            year => laravel::now().year(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            // Set on the page that follows a session somebody else ended.
            "signedOut" => request.session().ok().and_then(|session| session.get::<bool>("signed_out")),
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        let settings = laravel::config();
        let config = config.encrypt_history(true);

        if !settings.inertia.ssr {
            return config;
        }

        config.ssr(
            HttpGateway::new()
                .url(&settings.section::<SsrConfig>().url)
                .hot_file(settings.app.public_path("hot"))
                .bundle(settings.app.base_path.join("bootstrap/ssr/app.js"))
                .watch(settings.app.debug),
        )
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
