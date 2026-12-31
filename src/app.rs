use laravel::config::mail::MailerConfig;
use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::http::StatusCode;
use laravel::http::middleware::{ConvertEmptyStringsToNull, TrimStrings};
use laravel::redis::client::RedisError;
use laravel::time::ToSpan;
use laravel::{Application, inertia, model};

use crate::config::accounts::AccountsConfig;
use crate::config::blocking::BlockingConfig;
use crate::config::discussions::DiscussionsConfig;
use crate::config::friends::FriendsConfig;
use crate::config::handles::HandleConfig;
use crate::config::invitations::InvitationsConfig;
use crate::config::navigation::NavigationConfig;
use crate::config::notifications::NotificationsConfig;
use crate::config::onboarding::OnboardingConfig;
use crate::config::passwords::PasswordsConfig;
use crate::config::posts::PostsConfig;
use crate::config::reaction_sets::ReactionSetsConfig;
use crate::config::registration::RegistrationConfig;
use crate::config::security::{LoginWindow, SecurityConfig};
use crate::config::ssr::SsrConfig;
use crate::config::verification::VerificationConfig;
use crate::domain::login::{ACCOUNT_LIMIT, INPUT_LIMIT, REMEMBER_DAYS, SOURCE_LIMIT};
use crate::http::middleware::stale_session::keep_newer_cookie;
use crate::http::middleware::{HandleInertiaRequests, guard_sessions, localize, refresh_own_choices};
use crate::mail::smtp::{SmtpConfig, SmtpTransport};
use crate::models::User;
use crate::{routes, translations};

/// How soon a refused request is worth repeating while a service is away.
const RETRY_AFTER_SECONDS: &str = "5";

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, env| {
            // Set here so that pages, validation, messages and mail all follow one choice.
            config.app.locale = translations::offered(&config.app.locale, &config.app.fallback_locale)
                .expect("lang/locales.json lists the interface languages");
            config.set(SmtpConfig {
                host: env.get("SMTP_HOST").unwrap_or_else(|| "127.0.0.1".to_owned()),
                port: env.get("SMTP_PORT").unwrap_or(1025),
                encryption: env
                    .get::<String>("SMTP_ENCRYPTION")
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "none".to_owned()),
                username: env.get::<String>("SMTP_USERNAME").filter(|value| !value.is_empty()),
                password: env.get::<String>("SMTP_PASSWORD").filter(|value| !value.is_empty()),
            });
            config.mail.add_mailer("smtp", MailerConfig::custom("smtp"));
            config.set(BlockingConfig {
                request_pause_days: env.get("BLOCK_REQUEST_PAUSE_DAYS").unwrap_or(7),
            });
            config.set(FriendsConfig {
                request_expiry_days: env.get("FRIEND_REQUEST_EXPIRY_DAYS").unwrap_or(90),
                cooldown_days: env.get("FRIEND_REQUEST_COOLDOWN_DAYS").unwrap_or(30),
                pending_limit: env.get("FRIEND_REQUEST_PENDING_LIMIT").unwrap_or(100),
                burst_per_hour: env.get("FRIEND_REQUEST_BURST_PER_HOUR").unwrap_or(20),
                introduction_days: env.get("INTRODUCTION_EXPIRY_DAYS").unwrap_or(30),
            });
            config.set(PostsConfig {
                max_chars: env.get("POST_MAX_CHARS").unwrap_or(5000),
                max_images: env.get("POST_MAX_IMAGES").unwrap_or(10),
                undo_seconds: env.get("POST_UNDO_SECONDS").unwrap_or(30),
                max_pins: env.get("POST_MAX_PINS").unwrap_or(3),
                trash_days: env.get("POST_TRASH_DAYS").unwrap_or(30),
                neighbour_minutes: env.get("POST_NEIGHBOUR_MINUTES").unwrap_or(30),
                skip_after_hours: env.get("POST_SKIP_AFTER_HOURS").unwrap_or(24),
                max_coauthors: env.get("POST_MAX_COAUTHORS").unwrap_or(5),
                expiry_warning_hours: env.get("POST_EXPIRY_WARNING_HOURS").unwrap_or(24),
                link_previews: env.get("LINK_PREVIEWS_ENABLED").unwrap_or(false),
            });
            config.set(DiscussionsConfig::new(
                env.get::<String>("DISCUSSION_EDITORS").as_deref(),
            ));
            config.set(ReactionSetsConfig::new(
                env.get::<String>("REACTION_SET_EDITORS").as_deref(),
            ));
            let invited = InvitationsConfig::default();
            config.set(InvitationsConfig {
                mail: env.get("INVITATION_MAIL_ENABLED").unwrap_or(invited.mail),
                daily_mail: env.get("INVITATION_DAILY_MAIL").unwrap_or(invited.daily_mail),
                daily_per_address: env
                    .get("INVITATION_DAILY_PER_ADDRESS")
                    .unwrap_or(invited.daily_per_address),
                open_limit: env.get("INVITATION_OPEN_LIMIT").unwrap_or(invited.open_limit),
                domain_uses: env.get("INVITATION_DOMAIN_USES").unwrap_or(invited.domain_uses),
            });
            config.set(HandleConfig {
                cooldown_days: env.get("HANDLE_COOLDOWN_DAYS").unwrap_or(30),
                reservation_days: env.get("HANDLE_RESERVATION_DAYS").unwrap_or(90),
                redirect_days: env.get("HANDLE_REDIRECT_DAYS").unwrap_or(30),
            });
            config.set(OnboardingConfig::new(env.get("ONBOARDING_INTERESTS")));
            config.set(NavigationConfig::new(env.get::<String>("DISABLED_MODULES").as_deref()));
            let quiet = NotificationsConfig::default();
            config.set(NotificationsConfig {
                mail: env.get("NOTIFY_MAIL_ENABLED").unwrap_or(false),
                push: env.get("NOTIFY_PUSH_ENABLED").unwrap_or(false),
                push_transport: env.get("PUSH_TRANSPORT").unwrap_or(quiet.push_transport),
                push_public_key: env.get("PUSH_VAPID_PUBLIC_KEY").unwrap_or_default(),
                mail_batch: env.get("NOTIFY_BATCH_MAIL").unwrap_or(quiet.mail_batch),
                push_batch: env.get("NOTIFY_BATCH_PUSH").unwrap_or(quiet.push_batch),
                mail_per_minute: env.get("NOTIFY_MAIL_PER_MINUTE").unwrap_or(quiet.mail_per_minute),
                push_per_minute: env.get("NOTIFY_PUSH_PER_MINUTE").unwrap_or(quiet.push_per_minute),
                delivery_days: env.get("NOTIFY_DELIVERY_DAYS").unwrap_or(quiet.delivery_days),
            });
            let rules = RegistrationConfig::default();
            config.set(RegistrationConfig {
                open: env.get("REGISTRATION_OPEN").unwrap_or(rules.open),
                closed_reason: env
                    .get::<String>("REGISTRATION_CLOSED_REASON")
                    .filter(|reason| !reason.is_empty()),
                // Set to something that is not a number, such as `none`, means there is no rule.
                minimum_age: env
                    .get::<String>("REGISTRATION_MINIMUM_AGE")
                    .map_or(rules.minimum_age, |age| age.parse().ok()),
                age_timezone: env.get("REGISTRATION_AGE_TIMEZONE").unwrap_or(rules.age_timezone),
                leap_day_is_march_first: env
                    .get::<String>("REGISTRATION_LEAP_DAY")
                    .is_none_or(|day| day != "02-28"),
                marketing: env.get("REGISTRATION_MARKETING").unwrap_or(rules.marketing),
                marketing_offer: env.get("REGISTRATION_MARKETING_OFFER").unwrap_or(rules.marketing_offer),
                receipt_minutes: env.get("REGISTRATION_RECEIPT_MINUTES").unwrap_or(rules.receipt_minutes),
            });
            let positive = |name: &str, default: i64| env.get(name).filter(|value: &i64| *value > 0).unwrap_or(default);
            config.set(VerificationConfig {
                link_minutes: positive("VERIFICATION_LINK_MINUTES", 60),
                preview_minutes: positive("VERIFICATION_PREVIEW_MINUTES", 15),
                resend_seconds: positive("VERIFICATION_RESEND_SECONDS", 60),
                window_letters: env
                    .get("VERIFICATION_LETTERS")
                    .filter(|letters| *letters > 0)
                    .unwrap_or(5),
                window_minutes: positive("VERIFICATION_LETTERS_MINUTES", 60),
                pending_days: env.get("PENDING_ACCOUNT_DAYS").filter(|days: &i64| *days > 0),
            });
            config.set(AccountsConfig {
                recovery_alert_email: env
                    .get::<String>("RECOVERY_ALERT_EMAIL")
                    .filter(|email| !email.is_empty()),
                password_reset_days: env.get("PASSWORD_RESET_KEPT_DAYS").unwrap_or(30),
                recovery_request_days: env.get("RECOVERY_REQUEST_KEPT_DAYS").unwrap_or(180),
                login_device_days: env.get("LOGIN_DEVICE_KEPT_DAYS").unwrap_or(365),
                security_notice_days: env.get("SECURITY_NOTICE_KEPT_DAYS").unwrap_or(365),
            });
            // A value that is not a number is kept as unreadable rather than replaced by the default.
            let number = |name: &str, default: usize| {
                env.get::<String>(name)
                    .map_or(Some(default), |value| value.trim().parse().ok())
            };
            config.set(PasswordsConfig {
                min_length: number("PASSWORD_MIN_LENGTH", 15),
                max_length: number("PASSWORD_MAX_LENGTH", 128),
                max_bytes: number("PASSWORD_MAX_BYTES", 512),
                reveal_seconds: number("PASSWORD_REVEAL_SECONDS", 10).and_then(|seconds| seconds.try_into().ok()),
            });
            config.set(SecurityConfig {
                session_absolute_hours: env.get("SESSION_ABSOLUTE_HOURS").unwrap_or(720),
                max_sessions: env.get("MAX_SESSIONS").unwrap_or(10),
                fresh_auth_minutes: env.get("FRESH_AUTH_MINUTES").unwrap_or(15),
                session_record_days: env.get("SESSION_RECORD_KEPT_DAYS").unwrap_or(90),
                email_change_hours: env.get("EMAIL_CHANGE_HOURS").unwrap_or(24),
                code_minutes: env.get("CODE_MINUTES").unwrap_or(30),
                email_revert_days: env.get("EMAIL_REVERT_DAYS").unwrap_or(7),
                login_source: LoginWindow {
                    tries: env.get("LOGIN_SOURCE_LIMIT").unwrap_or(SOURCE_LIMIT),
                    minutes: env.get("LOGIN_SOURCE_MINUTES").unwrap_or(15),
                },
                login_input: LoginWindow {
                    tries: env.get("LOGIN_INPUT_LIMIT").unwrap_or(INPUT_LIMIT),
                    minutes: env.get("LOGIN_INPUT_MINUTES").unwrap_or(15),
                },
                login_failures: LoginWindow {
                    tries: env.get("LOGIN_FAILURE_LIMIT").unwrap_or(ACCOUNT_LIMIT),
                    minutes: env.get("LOGIN_FAILURE_MINUTES").unwrap_or(15),
                },
            });
            config.set(SsrConfig {
                url: env
                    .get("INERTIA_SSR_URL")
                    .unwrap_or_else(|| SsrConfig::DEFAULT_URL.to_owned()),
            });
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |app, _mailer| {
                SmtpTransport::new(app.config().section::<SmtpConfig>())
            });
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>()
                .remember_for(i64::from(REMEMBER_DAYS).days());
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_errors(|errors, _| {
            // A failed submission must not park a reset token, a one-time code or a password
            // sent under another name in the session.
            errors.dont_flash(["token", "code", "sessions_password"]);
            // Without Redis there are no sessions, limits or queue: the request is refused as
            // unavailable, never served without them.
            errors.status::<RedisError>(StatusCode::SERVICE_UNAVAILABLE);
            errors.respond(|response, _, _| {
                if response.status() == StatusCode::SERVICE_UNAVAILABLE {
                    response.with_header("retry-after", RETRY_AFTER_SECONDS)
                } else {
                    response
                }
            });
        })
        .with_middleware(|middleware, _| {
            // The words of a post stay as typed: its formatting counts them, and code keeps
            // its indentation.
            // A name is trimmed by its own rule, which also says what counts as a space.
            middleware.replace(TrimStrings::except(["blocks.*", "before.*", "display_name"]));
            middleware.replace(ConvertEmptyStringsToNull::except(["blocks.*", "before.*"]));
            // A local nginx terminates HTTPS and forwards the request.
            middleware.trust_proxies(["127.0.0.1", "::1"]);
            middleware.web(|web| {
                // Outside the session middleware, whose cookies it may take back, and inside the
                // one that decrypts what the browser sent.
                web.remove::<EncryptCookies>();
                web.prepend(keep_newer_cookie);
                web.prepend(EncryptCookies::default());
                // First, so that whatever answers does so in the visitor's language.
                web.append(localize);
                web.append(inertia::middleware(HandleInertiaRequests));
                web.append(guard_sessions);
                web.append(refresh_own_choices);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
