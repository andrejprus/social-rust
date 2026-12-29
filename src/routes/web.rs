use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequirePassword, RequireVerifiedEmail};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{account, auth, confirmation, pages, passwords, profile, two_factor, verification};

pub fn routes(route: &mut Router) {
    route.get("/", auth::root);

    route.middleware(RedirectIfAuthenticated).group(guest);
    route.middleware(Authenticate).group(signed_in);
    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(verified);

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
    route.get("/two-factor-challenge", two_factor::show_challenge);
    route.post("/two-factor-challenge", two_factor::challenge);
}

fn signed_in(route: &mut Router) {
    route.post("/logout", auth::logout);

    route.get("/confirm-password", confirmation::show);
    route
        .post("/confirm-password", confirmation::confirm)
        .middleware(Throttle::per_minute(5).bucket("confirm-password"));

    route.get("/verify-email", verification::notice);
    route
        .post("/verify-email", verification::resend)
        .middleware(Throttle::per_minute(6).bucket("verification-resend"));
    route
        .get("/verify-email/{id}/{hash}", verification::verify)
        .middleware(Throttle::per_minute(6).bucket("verification-verify"));

    route.get("/settings/profile", profile::edit);
    route.put("/settings/profile", profile::update);
    route.post("/settings/avatar", profile::update_avatar);
    route.delete("/settings/avatar", profile::destroy_avatar);

    route.middleware(RequirePassword::default()).group(sensitive);
}

/// Account settings that ask for the password again.
fn sensitive(route: &mut Router) {
    route.get("/settings/security", account::security);
    route.put("/settings/email", account::update_email);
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
    route.get("/home", pages::home);
    route.get("/profile", pages::profile);
    route.get("/friends", pages::friends);
    route.get("/messages", pages::messages);
    route.get("/groups", pages::groups);
    route.get("/videos", pages::videos);
    route.get("/marketplace", pages::marketplace);
    route.get("/notifications", pages::notifications);
    route.get("/saved", pages::saved);
}
