use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::ssr::SsrConfig;
use crate::config::verification::VerificationConfig;
use crate::http::middleware::HandleInertiaRequests;
use crate::mail::smtp::{SmtpConfig, SmtpTransport};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, env| {
            config.set(SmtpConfig {
                host: env.get("SMTP_HOST").unwrap_or_else(|| "127.0.0.1".to_owned()),
                port: env.get("SMTP_PORT").unwrap_or(1025),
            });
            config.mail.add_mailer("smtp", MailerConfig::custom("smtp"));
            config.set(VerificationConfig {
                purge_after_days: env.get("UNVERIFIED_ACCOUNT_DAYS").unwrap_or(7),
            });
            config.set(SsrConfig {
                url: env
                    .get("INERTIA_SSR_URL")
                    .unwrap_or_else(|| SsrConfig::DEFAULT_URL.to_owned()),
            });
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |app, _mailer| {
                Ok(SmtpTransport::new(app.config().section::<SmtpConfig>()))
            });
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            // A local nginx terminates HTTPS and forwards the request.
            middleware.trust_proxies(["127.0.0.1", "::1"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
