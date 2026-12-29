use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequirePassword, RequireVerifiedEmail};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::middleware::require_onboarded;

use crate::http::handlers::{
    account, auth, avatar, confirmation, handle, name, onboarding, pages, passwords, privacy, privacy_check,
    privacy_exceptions, privacy_reach, profile, recovery, two_factor, verification,
};

pub fn routes(route: &mut Router) {
    route.get("/", auth::root);
    route.get("/register/check-email", auth::check_email);
    route.get("/terms", pages::terms);
    route.get("/privacy", pages::privacy);
    route.get("/u/{handle}", onboarding::card);
    route.get("/profiles/{id}", handle::permalink);
    route.get("/avatars/users/{file}", avatar::show);

    route.middleware(RedirectIfAuthenticated).group(guest);
    route.middleware(Authenticate).group(signed_in);
    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(verified);
    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .middleware(require_onboarded)
        .group(members);

    route.fallback(async || laravel::abort(404));
}

fn guest(route: &mut Router) {
    route.get("/login", auth::show_login);
    route.post("/login", auth::login);
    route.get("/register", auth::show_register);
    route
        .post("/register", auth::register)
        .middleware(Throttle::per_minute(10).bucket("register"));
    route.get("/forgot-password", passwords::show_forgot_password);
    route
        .post("/forgot-password", passwords::send_reset_link)
        .middleware(Throttle::per_minute(5).bucket("forgot-password"));
    route.get("/reset-password/{token}", passwords::show_reset_password);
    route
        .post("/reset-password", passwords::reset_password)
        .middleware(Throttle::per_minute(5).bucket("reset-password"));
    route.get("/account-recovery", recovery::create);
    route
        .post("/account-recovery", recovery::store)
        .middleware(Throttle::per_minute(5).bucket("account-recovery"));
    route.get("/two-factor-challenge", two_factor::show_challenge);
    route.post("/two-factor-challenge", two_factor::challenge);
}

fn signed_in(route: &mut Router) {
    route.post("/logout", auth::logout);

    route.get("/confirm-password", confirmation::show);
    route
        .post("/confirm-password", confirmation::confirm)
        .middleware(Throttle::per_minute(5).bucket("confirm-password"));

    route.get("/email/verify", verification::notice);
    route
        .post("/email/resend", verification::resend)
        .middleware(Throttle::per_minute(6).bucket("verification-resend"));
    route
        .get("/email/verify/{id}/{hash}", verification::preview)
        .middleware(Throttle::per_minute(20).bucket("verification-preview"));
    route
        .post("/email/confirm", verification::confirm)
        .middleware(Throttle::per_minute(10).bucket("verification-confirm"));

    route.post("/settings/avatar", profile::update_avatar);
    route.delete("/settings/avatar", profile::destroy_avatar);

    route.middleware(RequirePassword::default()).group(sensitive);
}

/// Account settings that ask for the password again.
fn sensitive(route: &mut Router) {
    route.get("/settings/security", account::security);
    route
        .put("/settings/email", account::update_email)
        .middleware(Throttle::per_minute(6).bucket("email-change"));
    route.put("/settings/password", account::update_password);
    route.delete("/settings/sessions", account::logout_other_sessions);

    route.get("/settings/two-factor", two_factor::show);
    route.post("/settings/two-factor", two_factor::enable);
    route.post("/settings/two-factor/confirm", two_factor::confirm);
    route.post(
        "/settings/two-factor/recovery-codes",
        two_factor::regenerate_recovery_codes,
    );
    route.delete("/settings/two-factor", two_factor::disable);

    route.get("/settings/delete-account", account::confirm_deletion);
    route.delete("/settings/account", account::destroy);
}

fn verified(route: &mut Router) {
    route.get("/onboarding", onboarding::show);
    route.patch("/onboarding/interests", onboarding::interests);
    route.patch("/onboarding/{step}", onboarding::update);
    route.post("/onboarding/finish", onboarding::finish);
    route
        .get("/settings/handle/availability", handle::availability)
        .middleware(Throttle::per_minute(30).bucket("handle-availability"));
}

/// Pages for accounts that finished the questionnaire.
fn members(route: &mut Router) {
    route.get("/feed", pages::feed);
    route.get("/people", pages::people);
    route.get("/messages", pages::messages);
    route.get("/groups", pages::groups);
    route.get("/videos", pages::videos);
    route.get("/marketplace", pages::marketplace);
    route.get("/notifications", pages::notifications);
    route.get("/saved", pages::saved);
    route.get("/design/icons", pages::icon_catalog);
    route.get("/settings/profile", profile::edit);
    route.put("/settings/profile", profile::update);
    route.get("/settings/name", name::edit);
    route.put("/settings/name", name::update);
    route
        .put("/settings/handle", handle::update)
        .middleware(Throttle::per_minute(10).bucket("handle-change"));
    route.delete("/settings/handle-redirects/{id}", handle::destroy_redirect);
    route
        .post("/settings/handle-disputes", handle::store_dispute)
        .middleware(Throttle::per_hour(5).bucket("handle-dispute"));
    route.group(privacy_settings);
}

/// Who may see what: the owner's own screen only, so no address names an account.
fn privacy_settings(route: &mut Router) {
    route.get("/settings/privacy", privacy::edit);
    route.put("/settings/privacy", privacy::update);
    route
        .post("/settings/privacy/exceptions", privacy_exceptions::store)
        .middleware(Throttle::per_minute(20).bucket("privacy-exception"));
    route.delete("/settings/privacy/exceptions/{id}", privacy_exceptions::destroy);
    route
        .get("/settings/privacy/check", privacy_check::show)
        .middleware(Throttle::per_minute(20).bucket("privacy-check"));
    route
        .get("/settings/privacy/reach", privacy_reach::show)
        .middleware(Throttle::per_minute(60).bucket("privacy-reach"));
}
