use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::middleware::{
    changes_relations, leave_registration, one_at_a_time, require_current_terms, require_fresh_password,
    require_friends_module, require_onboarded, require_open_credentials, require_verified_email, throttle_credentials,
    throttle_live_checks, throttle_registration,
};

use crate::http::handlers::{
    account, alert_rules, auth, avatar, blocks, change_confirmations, change_disputes, circles, comment_marks,
    comments, confirmation, consent, contacts, discussions, email_changes, feed, feed_choices, feed_reads, feed_rules,
    feed_set_covers, feed_set_parts, feed_set_sharing, feed_sets, feed_settings, feed_sources, follows,
    friend_requests, friend_settings, friends, handle, insights, introductions, invitation_landing, invitations,
    locale, name, navigation_preferences, notification_decision, notification_deliveries, notification_pin,
    notification_read, notification_settings, notification_snooze, notifications, onboarding, pages, password_renewal,
    passwords, people, placeholders, post_audience, post_coauthors, post_drafts, post_expiry, post_life,
    post_link_cards, post_mentions, post_polls, post_schedule, posts, presence, privacy, privacy_check,
    privacy_exceptions, privacy_posts, privacy_reach, profile, profile_background, promotions, push, reaction_items,
    reaction_sets, reaction_settings, reactions, recovery, session_extension, session_limit, sessions, starter_sets,
    thread_follows, thread_settings, two_factor, verification, verification_address, verification_link, welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", auth::root);
    route.get("/register/check-email", auth::check_email);
    route.get("/terms", pages::terms);
    route.get("/privacy", pages::privacy);
    route.get("/about", pages::about);
    route.get("/help", pages::help);
    route.get("/contact", pages::contact);
    route.get("/report", pages::report);
    route.get("/community-rules", pages::community_rules);
    route.get("/cookies", pages::cookies);
    route.group(former_addresses);
    route.get("/u/{handle}", onboarding::card);
    route.get("/profiles/{id}", handle::permalink);
    route.get("/avatars/users/{file}", avatar::show);
    route.group(reading_posts);
    route.group(reporting_views);
    // Open to the signed in too: a link that silently led elsewhere would look broken.
    route.get("/reset-password/{token}", passwords::show_reset_password);
    route.group(invited);
    route.group(confirmation_links);
    route
        .post("/register/locale", locale::store)
        .middleware(Throttle::per_minute(30).bucket("locale"));
    // For whoever holds the signed link, signed in or not.
    route.get("/account/changes/{id}/dispute", change_disputes::show);
    route.post("/account/changes/{id}/dispute", change_disputes::store);

    route.middleware(leave_registration).group(registration);
    // Its own handler answers a form left open while another tab signed in.
    route.post("/login", auth::login);
    route.middleware(RedirectIfAuthenticated).group(guest);
    route.middleware(Authenticate).group(signed_in);
    route
        .middleware(Authenticate)
        .middleware(require_verified_email)
        .middleware(require_current_terms)
        .group(verified);
    route
        .middleware(Authenticate)
        .middleware(require_verified_email)
        .middleware(require_current_terms)
        .middleware(require_onboarded)
        .group(members);

    route.fallback(async || laravel::abort(404));
}

/// Where a confirmation letter leads, signed in or not. Opening any of it changes nothing about
/// an account.
fn confirmation_links(route: &mut Router) {
    route.get("/email/verify/preview", verification_link::preview);
    route
        .get("/email/verify/{id}/{hash}", verification_link::entry)
        .middleware(Throttle::per_minute(20).bucket("verification-preview"));
    route
        .post("/email/verify/sign-in", verification_link::sign_in_first)
        .middleware(Throttle::per_minute(20).bucket("verification-sign-in"));
    route
        .post("/email/verify/cancel", verification_link::cancel)
        .middleware(Throttle::per_minute(20).bucket("verification-cancel"));
}

/// Addresses that moved. Each leads to its present form, whose own guard decides who gets in.
fn former_addresses(route: &mut Router) {
    route.get("/home", placeholders::former_home);
    route.get("/settings", placeholders::former_settings);
}

/// Signed in or half way through signing in leads to the step the account is at.
fn registration(route: &mut Router) {
    route.get("/register", auth::show_register);
    route
        .post("/register", auth::register)
        .middleware(throttle_registration);
}

fn guest(route: &mut Router) {
    route.get("/login", auth::show_login);
    route.post("/login/cancel", auth::cancel);
    route.get("/forgot-password", passwords::show_forgot_password);
    route
        .post("/forgot-password", passwords::send_reset_link)
        .middleware(Throttle::per_minute(5).bucket("forgot-password"));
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
    route.get("/consent", consent::show);
    route.post("/consent", consent::store);

    route.get("/confirm-password", confirmation::show);
    route
        .post("/confirm-password", confirmation::confirm)
        .middleware(Throttle::per_minute(5).bucket("confirm-password"));

    // Offered after a second factor, when the stored form of the password is outdated.
    route.get("/settings/password/renewal", password_renewal::show);
    route
        .post("/settings/password/renewal", password_renewal::store)
        .middleware(Throttle::per_minute(5).bucket("password-renewal"));
    route.delete("/settings/password/renewal", password_renewal::destroy);

    route.get("/email/verify", verification::notice);
    route
        .post("/email/resend", verification::resend)
        .middleware(Throttle::per_minute(6).bucket("verification-resend"));
    route
        .post("/email/switch-account", verification_link::switch)
        .middleware(Throttle::per_minute(10).bucket("verification-switch"));
    route
        .post("/email/confirm", verification::confirm)
        .middleware(Throttle::per_minute(10).bucket("verification-confirm"));

    // Reading the list and ending the session in use need no password.
    route.get("/settings/sessions", sessions::index);
    // Its form carries the password, so no second prompt stands in front of it.
    route
        .delete("/settings/sessions", account::logout_other_sessions)
        .middleware(Throttle::per_minute(5).bucket("sessions-others"));
    route.get("/settings/sessions/limit", session_limit::show);
    route
        .post("/settings/sessions/limit", session_limit::store)
        .middleware(Throttle::per_minute(30).bucket("session-limit"));
    route
        .post("/settings/sessions/current/extension", session_extension::store)
        .middleware(Throttle::per_minute(30).bucket("session-extend"));

    // An account that has not confirmed its address can do what is above and what `sensitive`
    // holds: confirm or correct the address, look after its sessions and delete itself.
    route.middleware(require_fresh_password).group(sensitive);
    route.middleware(require_verified_email).group(of_confirmed_accounts);
}

/// Holding an invitation: with or without an account. Reading changes nothing.
fn invited(route: &mut Router) {
    let answers = || Throttle::per_minute(20).bucket("invitation-answer");
    route
        .get("/invite/{code}", invitation_landing::open)
        .middleware(Throttle::per_minute(20).bucket("invitation-open"));
    route
        .get("/invitation", invitation_landing::show)
        .middleware(Throttle::per_minute(60).bucket("invitation-show"));
    route
        .post("/invitation/decline", invitation_landing::decline)
        .middleware(answers());
    route
        .post("/invitation/opt-out", invitation_landing::opt_out)
        .middleware(answers());
    route
        .post("/invitation/renewal", invitation_landing::renewal)
        .middleware(answers());
}

/// Changes that could take an account over or end it, open also before the address is confirmed:
/// the password must have been confirmed lately. The pages ask too, before anything is typed
/// into them.
fn sensitive(route: &mut Router) {
    route
        .delete("/settings/sessions/{id}", sessions::destroy)
        .middleware(Throttle::per_minute(30).bucket("session-end"));
    route.get("/settings/delete-account", account::confirm_deletion);
    route.middleware(require_open_credentials).group(account_end);
}

/// Refused while a dispute freezes the account.
fn account_end(route: &mut Router) {
    // Correcting a mistyped address before it is confirmed.
    route.get("/email/address", verification_address::edit);
    route
        .patch("/email/address", verification_address::update)
        .middleware(Throttle::per_minute(6).bucket("email-address"));
    route.delete("/settings/account", account::destroy);
}

fn of_confirmed_accounts(route: &mut Router) {
    route.post("/settings/avatar", profile::update_avatar);
    route.delete("/settings/avatar", profile::destroy_avatar);
    route.middleware(require_fresh_password).group(account_security);
}

/// Account settings behind a fresh password.
fn account_security(route: &mut Router) {
    route.get("/settings/security", account::security);
    route.get("/settings/changes/count", account::history_count);
    // Giving up a change is never refused.
    route.delete("/settings/changes/{id}", email_changes::destroy);
    route.get("/settings/two-factor", two_factor::show);
    route.middleware(require_open_credentials).group(credential_changes);
}

/// How the account is entered: refused while a dispute freezes it.
fn credential_changes(route: &mut Router) {
    route
        .put("/settings/email", account::update_email)
        .middleware(throttle_credentials)
        .precognitive();
    route
        .post("/settings/changes/{id}/confirmation", change_confirmations::store)
        .middleware(throttle_credentials);
    route
        .post("/settings/changes/{id}/code", email_changes::resend)
        .middleware(throttle_credentials);
    route
        .post("/settings/contacts", contacts::store)
        .middleware(throttle_credentials)
        .precognitive();
    route
        .post("/settings/contacts/{id}/code", contacts::resend)
        .middleware(throttle_credentials);
    route
        .post("/settings/contacts/{id}/verification", contacts::verify)
        .middleware(throttle_credentials);
    route
        .put("/settings/contacts/{id}/primary", contacts::primary)
        .middleware(throttle_credentials);
    route
        .delete("/settings/contacts/{id}", contacts::destroy)
        .middleware(throttle_credentials);
    route
        .put("/settings/password", account::update_password)
        .middleware(Throttle::per_minute(10).bucket("password-change"));
    route.post("/settings/two-factor", two_factor::enable);
    route.post("/settings/two-factor/confirm", two_factor::confirm);
    route.post(
        "/settings/two-factor/recovery-codes",
        two_factor::regenerate_recovery_codes,
    );
    route.delete("/settings/two-factor", two_factor::disable);
}

fn verified(route: &mut Router) {
    route.get("/onboarding", onboarding::show);
    route.patch("/onboarding/interests", onboarding::interests);
    route
        .patch("/onboarding/{step}", onboarding::update)
        .middleware(throttle_live_checks)
        .precognitive();
    route.post("/onboarding/finish", onboarding::finish);
    route
        .post("/invitation/acceptance", invitation_landing::accept)
        .middleware(Throttle::per_minute(20).bucket("invitation-answer"));
    route
        .get("/settings/handle/availability", handle::availability)
        .middleware(Throttle::per_minute(30).bucket("handle-availability"));
    // The questionnaire counts too, before there is a profile.
    route
        .get("/settings/privacy/reach", privacy_reach::show)
        .middleware(Throttle::per_minute(60).bucket("privacy-reach"));
}

/// Pages for accounts that finished the questionnaire.
fn members(route: &mut Router) {
    route.group(feeds);
    route.group(notification_pages);
    route.group(alert_pages);
    route.get("/search", pages::search);
    route.group(finding_people);
    route.group(inviting);
    route.group(online);
    route.group(introduction);
    route.get("/sections", pages::sections);
    route
        .put("/settings/navigation", navigation_preferences::update)
        .middleware(Throttle::per_minute(60).bucket("navigation-preferences"));
    route
        .get("/navigation/tasks", navigation_preferences::tasks)
        .middleware(Throttle::per_minute(30).bucket("navigation-tasks"));
    route.get("/profile", handle::own);
    route.group(sections);
    route.group(create_screens);
    route.group(statistics);
    route.get("/design/icons", pages::icon_catalog);
    route.get("/settings/profile", profile::edit);
    route
        .put("/settings/profile", profile::update)
        .middleware(throttle_live_checks)
        .precognitive();
    route.get("/settings/profile/background", profile_background::edit);
    route
        .put("/settings/profile/background", profile_background::update)
        .middleware(Throttle::per_minute(30).bucket("profile-background"));
    route
        .post("/settings/profile/background/cities", profile_background::store_city)
        .middleware(Throttle::per_minute(30).bucket("profile-background"));
    route
        .post("/settings/profile/background/studies", profile_background::store_study)
        .middleware(Throttle::per_minute(30).bucket("profile-background"));
    route
        .post("/settings/profile/background/jobs", profile_background::store_job)
        .middleware(Throttle::per_minute(30).bucket("profile-background"));
    route
        .post(
            "/settings/profile/background/languages",
            profile_background::store_language,
        )
        .middleware(Throttle::per_minute(30).bucket("profile-background"));
    route
        .delete("/settings/profile/background/{kind}/{id}", profile_background::destroy)
        .middleware(Throttle::per_minute(30).bucket("profile-background"));
    route.get("/settings/name", name::edit);
    route
        .put("/settings/name", name::update)
        .middleware(throttle_live_checks)
        .precognitive();
    route
        .put("/settings/handle", handle::update)
        .middleware(Throttle::per_minute(10).bucket("handle-change"));
    route.delete("/settings/handle-redirects/{id}", handle::destroy_redirect);
    route
        .post("/settings/handle-disputes", handle::store_dispute)
        .middleware(Throttle::per_hour(5).bucket("handle-dispute"));
    route.group(writing_posts);
    route.group(discussing);
    route.group(curating);
    route.group(designing);
    route.middleware(one_at_a_time).group(privacy_settings);
    route.middleware(changes_relations).group(blocking_settings);
    route
        .middleware(require_friends_module)
        .middleware(changes_relations)
        .group(friend_pages);
    route
        .middleware(require_friends_module)
        .middleware(changes_relations)
        .group(circle_pages);
    route
        .middleware(require_friends_module)
        .middleware(changes_relations)
        .group(follow_pages);
    route
        .middleware(require_friends_module)
        .middleware(changes_relations)
        .group(starter_set_pages);
}

/// One's own invitations; every id is checked against the reader, and the fixed address comes
/// before `{id}`.
fn inviting(route: &mut Router) {
    let changes = || Throttle::per_minute(30).bucket("invitation-change");
    route.get("/invitations", invitations::index);
    route
        .post("/invitations", invitations::store)
        .middleware(changes())
        .middleware(throttle_live_checks)
        .precognitive();
    route
        .get("/invitations/count", invitations::count)
        .middleware(Throttle::per_minute(60).bucket("invitation-count"));
    route.get("/invitations/{id}", invitations::show);
    route
        .post("/invitations/{id}/mail", invitations::send)
        .middleware(changes());
    route
        .post("/invitations/{id}/replacement", invitations::replace)
        .middleware(changes());
    route
        .delete("/invitations/{id}", invitations::destroy)
        .middleware(changes());
}

/// The introduction of a new member.
fn introduction(route: &mut Router) {
    let changes = || Throttle::per_minute(60).bucket("welcome");
    route.get("/welcome", welcome::show);
    route.post("/welcome/step", welcome::step).middleware(changes());
    route.post("/welcome/skip", welcome::skip).middleware(changes());
    route.post("/welcome/finish", welcome::finish).middleware(changes());
    route.post("/welcome/replay", welcome::replay).middleware(changes());
    route.put("/welcome/home-tab", welcome::home_tab).middleware(changes());
    route
        .put("/welcome/empty-feed", welcome::empty_feed)
        .middleware(changes());
}

/// The online status. The fixed address comes before `/friends/{id}`, and reading statuses has
/// its own limit on top of the batch size.
fn online(route: &mut Router) {
    let changes = || Throttle::per_minute(30).bucket("presence-change");
    route
        .post("/presence/heartbeat", presence::heartbeat)
        .middleware(Throttle::per_minute(20).bucket("presence-heartbeat"));
    route
        .get("/presence/status", presence::status)
        .middleware(Throttle::per_minute(60).bucket("presence-status"));
    route
        .get("/friends/presence", presence::index)
        .middleware(Throttle::per_minute(30).bucket("presence-friends"));
    route.get("/settings/presence", presence::edit);
    route.put("/settings/presence", presence::update).middleware(changes());
    route
        .put("/settings/presence/status", presence::manual)
        .middleware(changes());
    route
        .post("/settings/presence/exclusions", presence::store_exclusion)
        .middleware(changes());
    route
        .delete("/settings/presence/exclusions/{id}", presence::destroy_exclusion)
        .middleware(changes());
    route
        .put("/settings/presence/devices/{id}", presence::device)
        .middleware(changes());
}

/// People search. One limit covers the list, its count and opening an address, so that
/// guessing cannot be spread across them.
fn finding_people(route: &mut Router) {
    route
        .get("/people", people::index)
        .middleware(Throttle::per_minute(60).bucket("people-search"));
    route
        .get("/people/count", people::count)
        .middleware(Throttle::per_minute(60).bucket("people-search"));
    route
        .post("/people/suggestions", people::refresh)
        .middleware(Throttle::per_minute(60).bucket("people-search"));
    route
        .put("/people/suggestions/{user}/hide", people::hide)
        .middleware(Throttle::per_minute(60).bucket("people-search"));
    route
        .put("/people/suggestions/{user}/pause", people::pause)
        .middleware(Throttle::per_minute(60).bucket("people-search"));
    route
        .post("/people/link", people::open)
        .middleware(Throttle::per_minute(60).bucket("people-search"));
}

/// The reader's own sets. The fixed addresses come before the ones with a number.
fn feed_set_pages(route: &mut Router) {
    route.get("/feed/sets", feed_sets::index);
    route
        .post("/feed/sets", feed_sets::store)
        .middleware(Throttle::per_minute(30).bucket("feed-set"));
    route
        .put("/feed/sets/order", feed_sets::order)
        .middleware(Throttle::per_minute(60).bucket("feed-set-order"));
    route
        .get("/feed/sets/compare", feed_sets::compare)
        .middleware(Throttle::per_minute(30).bucket("feed-set-compare"));
    route.get("/feed/sets/{id}", feed_sets::show);
    route.get("/feed/sets/{id}/cover", feed_set_covers::show);
    route
        .post("/feed/sets/{id}/cover", feed_set_covers::store)
        .middleware(Throttle::per_minute(20).bucket("feed-set-cover"));
    route
        .delete("/feed/sets/{id}/cover", feed_set_covers::destroy)
        .middleware(Throttle::per_minute(20).bucket("feed-set-cover"));
    route
        .put("/feed/sets/{id}", feed_sets::update)
        .middleware(Throttle::per_minute(60).bucket("feed-set"));
    route
        .delete("/feed/sets/{id}", feed_sets::destroy)
        .middleware(Throttle::per_minute(30).bucket("feed-set"));
    route
        .put("/feed/sets/{id}/menu", feed_sets::menu)
        .middleware(Throttle::per_minute(60).bucket("feed-set"));
    route
        .post("/feed/sets/{id}/fork", feed_set_sharing::fork)
        .middleware(Throttle::per_minute(10).bucket("feed-set-copy"));
    route
        .post("/feed/sets/{id}/sources", feed_set_parts::store_source)
        .middleware(Throttle::per_minute(60).bucket("feed-set-part"));
    route
        .put("/feed/sets/{id}/sources/{source}", feed_set_parts::update_source)
        .middleware(Throttle::per_minute(60).bucket("feed-set-part"));
    route
        .delete("/feed/sets/{id}/sources/{source}", feed_set_parts::destroy_source)
        .middleware(Throttle::per_minute(60).bucket("feed-set-part"));
    route
        .post("/feed/sets/{id}/criteria", feed_set_parts::store_criterion)
        .middleware(Throttle::per_minute(60).bucket("feed-set-part"));
    route
        .delete(
            "/feed/sets/{id}/criteria/{criterion}",
            feed_set_parts::destroy_criterion,
        )
        .middleware(Throttle::per_minute(60).bucket("feed-set-part"));
    route
        .post("/feed/sets/{id}/test", feed_set_parts::test)
        .middleware(Throttle::per_minute(30).bucket("feed-set-test"));
    route
        .put("/feed/sets/{id}/share", feed_set_sharing::publish)
        .middleware(Throttle::per_minute(30).bucket("feed-set"));
    route
        .delete("/feed/sets/{id}/share", feed_set_sharing::unpublish)
        .middleware(Throttle::per_minute(30).bucket("feed-set"));
    route
        .post("/feed/sets/{id}/updates", feed_set_sharing::apply)
        .middleware(Throttle::per_minute(30).bucket("feed-set"));
    route
        .get("/feed/shared/{token}", feed_set_sharing::show)
        .middleware(Throttle::per_minute(60).bucket("feed-shared"));
    route
        .post("/feed/shared/{token}", feed_set_sharing::copy)
        .middleware(Throttle::per_minute(10).bucket("feed-set-copy"));
}

/// The feed, its sources and how it opens. Every row belongs to the reader who asks.
fn feeds(route: &mut Router) {
    route.get("/feed", feed::show);
    route
        .get("/feed/count", feed::count)
        .middleware(Throttle::per_minute(60).bucket("feed-count"));
    route
        .put("/feed/reads", feed::seen)
        .middleware(Throttle::per_minute(120).bucket("feed-seen"));
    route
        .post("/feed/updates", feed::updates)
        .middleware(Throttle::per_minute(60).bucket("feed-updates"));
    route
        .put("/feed/reads/boundary", feed_reads::boundary)
        .middleware(Throttle::per_minute(30).bucket("feed-mark"));
    route
        .put("/feed/reads/{post}", feed_reads::read)
        .middleware(Throttle::per_minute(60).bucket("feed-mark"));
    route
        .delete("/feed/reads/{post}", feed_reads::unread)
        .middleware(Throttle::per_minute(60).bucket("feed-mark"));
    route
        .put("/feed/choices", feed_choices::store)
        .middleware(Throttle::per_minute(60).bucket("feed-choice"));
    route
        .delete("/feed/choices/{id}", feed_choices::destroy)
        .middleware(Throttle::per_minute(60).bucket("feed-choice"));
    route.get("/discussions", discussions::index);
    route
        .get("/discussions/count", discussions::count)
        .middleware(Throttle::per_minute(60).bucket("discussion-count"));
    route.get("/feed/history", feed_reads::history);
    route
        .delete("/feed/history/{post}", feed_reads::forget)
        .middleware(Throttle::per_minute(60).bucket("feed-history"));
    route.get("/feed/sources", feed_sources::index);
    route
        .post("/feed/sources", feed_sources::store)
        .middleware(Throttle::per_minute(30).bucket("feed-source"));
    route
        .delete("/feed/sources", feed_sources::destroy)
        .middleware(Throttle::per_minute(30).bucket("feed-source"));
    route
        .delete("/feed/sources/accidental", feed_sources::undo)
        .middleware(Throttle::per_minute(10).bucket("feed-source-undo"));
    route
        .put("/feed/faves", feed_sources::faves)
        .middleware(Throttle::per_minute(60).bucket("feed-faves"));
    route
        .post("/feed/mutes", feed_sources::mute)
        .middleware(Throttle::per_minute(30).bucket("feed-mute"));
    route.put("/feed/mutes/{id}", feed_sources::extend);
    route.delete("/feed/mutes/{id}", feed_sources::resume);
    route
        .get("/feed/explain/{post}", feed::explain)
        .middleware(Throttle::per_minute(60).bucket("feed-explain"));
    route
        .put("/feed/pin", feed::pin)
        .middleware(Throttle::per_minute(30).bucket("feed-pin"));
    route
        .delete("/feed/pin", feed::unpin)
        .middleware(Throttle::per_minute(30).bucket("feed-pin"));
    route.get("/feed/rules", feed_rules::index);
    route
        .post("/feed/rules", feed_rules::store)
        .middleware(Throttle::per_minute(30).bucket("feed-rule"));
    route
        .put("/feed/rules/order", feed_rules::order)
        .middleware(Throttle::per_minute(60).bucket("feed-rule-order"));
    route
        .post("/feed/rules/preview", feed_rules::preview)
        .middleware(Throttle::per_minute(30).bucket("feed-rule-preview"));
    route
        .post("/feed/rules/merge", feed_rules::merge)
        .middleware(Throttle::per_minute(30).bucket("feed-rule"));
    route
        .put("/feed/rules/session", feed_rules::restore)
        .middleware(Throttle::per_minute(30).bucket("feed-rule"));
    route
        .delete("/feed/rules/session", feed_rules::set_aside)
        .middleware(Throttle::per_minute(30).bucket("feed-rule"));
    route
        .put("/feed/rules/{id}", feed_rules::update)
        .middleware(Throttle::per_minute(60).bucket("feed-rule"));
    route
        .delete("/feed/rules/{id}", feed_rules::destroy)
        .middleware(Throttle::per_minute(30).bucket("feed-rule"));
    route.group(feed_set_pages);
    route.get("/settings/feed", feed_settings::edit);
    route.put("/settings/feed", feed_settings::update);
    route
        .put("/settings/feed/view", feed_settings::layout)
        .middleware(Throttle::per_minute(30).bucket("feed-view"));
    route
        .put("/settings/feed/view/reader", feed_settings::reader_width)
        .middleware(Throttle::per_minute(30).bucket("feed-view"));
    route
        .put("/settings/feed/weights", feed_settings::weights)
        .middleware(Throttle::per_minute(30).bucket("feed-weights"));
    route
        .put("/settings/feed/weights/alternative", feed_settings::alternative)
        .middleware(Throttle::per_minute(30).bucket("feed-weights"));
    route
        .post("/settings/feed/weights/preview", feed_settings::preview)
        .middleware(Throttle::per_minute(30).bucket("feed-weights-preview"));
    route
        .post("/settings/feed/weights/compare", feed_settings::compare)
        .middleware(Throttle::per_minute(30).bucket("feed-weights-preview"));
    route
        .post("/settings/feed/weights/undo", feed_settings::undo)
        .middleware(Throttle::per_minute(30).bucket("feed-weights"));
    route
        .post("/settings/feed/weights/reset", feed_settings::reset)
        .middleware(Throttle::per_minute(30).bucket("feed-weights"));
}

fn notification_pages(route: &mut Router) {
    route.get("/notifications", notifications::index);
    route
        .get("/notifications/count", notifications::count)
        .middleware(Throttle::per_minute(60).bucket("notification-count"));
    route
        .get("/notifications/summary", notifications::summary)
        .middleware(Throttle::per_minute(60).bucket("notification-summary"));
    route
        .get("/notifications/panel", notifications::panel)
        .middleware(Throttle::per_minute(60).bucket("notification-panel"));
    route.get("/notifications/{id}/open", notifications::open);
    route.group(push_registrations);
    let changes = || Throttle::per_minute(120).bucket("notification-change");
    route
        .delete("/notifications/{id}", notifications::destroy)
        .middleware(changes());
    route
        .put("/notifications/{id}/read", notification_read::store)
        .middleware(changes());
    route
        .delete("/notifications/{id}/read", notification_read::destroy)
        .middleware(changes());
    route
        .post("/notifications/read-all", notification_read::store_all)
        .middleware(changes());
    route
        .post("/notifications/seen", notification_read::seen)
        .middleware(changes());
    route
        .put("/notifications/{id}/snooze", notification_snooze::store)
        .middleware(changes());
    route
        .delete("/notifications/{id}/snooze", notification_snooze::destroy)
        .middleware(changes());
    route
        .put("/notifications/{id}/pin", notification_pin::store)
        .middleware(changes());
    route
        .delete("/notifications/{id}/pin", notification_pin::destroy)
        .middleware(changes());
    route
        .post("/notifications/{id}/decision", notification_decision::store)
        .middleware(changes_relations)
        .middleware(changes());
}

/// The browsers that are pushed to, and what the service worker tells back.
fn push_registrations(route: &mut Router) {
    let changes = || Throttle::per_minute(30).bucket("push-registration");
    route.post("/notifications/push", push::store).middleware(changes());
    route
        .post("/notifications/push/rotate", push::rotate)
        .middleware(changes());
    route
        .put("/notifications/push/{id}", push::update)
        .middleware(changes());
    route
        .delete("/notifications/push/{id}", push::destroy)
        .middleware(changes());
    route
        .post("/notifications/push/test", push::test)
        .middleware(Throttle::per_minute(3).bucket("push-test"));
    route
        .post("/notifications/push/receipts", push::receipt)
        .middleware(Throttle::per_minute(120).bucket("push-receipt"));
}

fn alert_pages(route: &mut Router) {
    route.get("/settings/notifications", notification_settings::edit);
    route.get("/settings/notifications/deliveries", notification_deliveries::index);
    route
        .get(
            "/settings/notifications/deliveries/count",
            notification_deliveries::count,
        )
        .middleware(Throttle::per_minute(60).bucket("delivery-count"));
    let changes = || Throttle::per_minute(60).bucket("alert-settings");
    route
        .put("/settings/notifications", notification_settings::update)
        .middleware(changes());
    route
        .put("/settings/notifications/matrix", notification_settings::matrix)
        .middleware(changes());
    route
        .post("/settings/notifications/preset", notification_settings::preset)
        .middleware(changes());
    route
        .put("/settings/notifications/noise", notification_settings::noise)
        .middleware(changes());
    route
        .post("/settings/notifications/rules", alert_rules::store)
        .middleware(changes());
    route
        .delete("/settings/notifications/rules/{id}", alert_rules::destroy)
        .middleware(changes());
    route
        .post("/settings/notifications/contacts", alert_rules::store_contact)
        .middleware(changes());
    route
        .delete("/settings/notifications/contacts/{id}", alert_rules::destroy_contact)
        .middleware(changes());
}

/// What readers' screens report about posts; guests read public ones too.
fn reporting_views(route: &mut Router) {
    route
        .post("/insights/events", insights::views)
        .middleware(Throttle::per_minute(120).bucket("insight-events"));
    route
        .post("/insights/reading", insights::visit)
        .middleware(Throttle::per_minute(120).bucket("insight-reading"));
}

/// An author's statistics, their own only.
fn statistics(route: &mut Router) {
    route.get("/insights", insights::index);
    route.get("/insights/reach", insights::reach);
    route.get("/insights/reading", insights::reading);
}

/// The modules that are not built yet, one honest screen each.
fn sections(route: &mut Router) {
    route.get("/messages", placeholders::messages);
    route.get("/groups", placeholders::groups);
    route.get("/videos", placeholders::videos);
    route.get("/marketplace", placeholders::marketplace);
    route.get("/saved", placeholders::saved);
    route.get("/events", placeholders::events);
    route.get("/pages", placeholders::pages);
    route.get("/forum", placeholders::forum);
    route.get("/wiki", placeholders::wiki);
    route.get("/places", placeholders::places);
    route.get("/trips", placeholders::trips);
    route.get("/learning", placeholders::learning);
    route.get("/jobs", placeholders::jobs);
    route.get("/services", placeholders::services);
    route.get("/shops", placeholders::shops);
    route.get("/photos", placeholders::photos);
    route.get("/stories", placeholders::stories);
    route.get("/articles", placeholders::articles);
    route.get("/polls", placeholders::polls);
    route.get("/plans", placeholders::plans);
    route.get("/games", placeholders::games);
    route.get("/memories", placeholders::memories);
    route.get("/wishlists", placeholders::wishlists);
    route.get("/goals", placeholders::goals);
    route.get("/reminders", placeholders::reminders);
    route.get("/journal", placeholders::journal);
    route.get("/dating", placeholders::dating);
}

/// Posts as anybody may read them; each handler asks the post's own audience.
fn discussing(route: &mut Router) {
    route
        .post("/posts/{post}/comments", comments::store)
        .middleware(Throttle::per_minute(20).bucket("comment-write"));
    route
        .get("/posts/{post}/thread-status", comments::status)
        .middleware(Throttle::per_minute(120).bucket("thread-status"));
    route
        .get("/posts/{post}/next-unread", comments::next_unread)
        .middleware(Throttle::per_minute(120).bucket("thread-next"));
    route
        .put("/posts/{post}/comment-reads", comments::read)
        .middleware(Throttle::per_minute(120).bucket("comment-reads"));
    route.get("/comments/{id}", comments::show);
    route
        .patch("/comments/{id}", comments::update)
        .middleware(Throttle::per_minute(30).bucket("comment-change"));
    route
        .delete("/comments/{id}", comments::destroy)
        .middleware(Throttle::per_minute(30).bucket("comment-change"));
    route.get("/comments/{id}/image", comments::picture);
    route
        .get("/comments/{id}/branch", comments::branch)
        .middleware(Throttle::per_minute(120).bucket("thread-branch"));
    route
        .put("/comments/{id}/hidden", comments::hide)
        .middleware(Throttle::per_minute(60).bucket("comment-hide"));
    route
        .delete("/comments/{id}/hidden", comments::unhide)
        .middleware(Throttle::per_minute(60).bucket("comment-hide"));
    route
        .post("/comments/{id}/promotion-requests", promotions::store)
        .middleware(Throttle::per_minute(10).bucket("promotion-ask"));
    route
        .patch("/promotion-requests/{id}", promotions::update)
        .middleware(Throttle::per_minute(30).bucket("promotion-answer"));
    route
        .put("/threads/{root}/state", comments::fold)
        .middleware(Throttle::per_minute(120).bucket("thread-state"));
    route
        .put("/threads/{root}/read", comments::read_branch)
        .middleware(Throttle::per_minute(60).bucket("thread-read"));
    route
        .put("/reactions/{type}/{id}", reactions::update)
        .middleware(Throttle::per_minute(60).bucket("reaction"));
    route
        .get("/reactions/{type}/{id}/people", reactions::people)
        .middleware(Throttle::per_minute(120).bucket("reaction-people"));
    route
        .put("/posts/{post}/follow", thread_follows::update)
        .middleware(Throttle::per_minute(30).bucket("thread-follow"));
    route
        .patch("/posts/{post}/thread-settings", thread_settings::update)
        .middleware(Throttle::per_minute(30).bucket("thread-settings"));
    route.get("/settings/reactions", reaction_settings::edit);
    route
        .put("/settings/reactions", reaction_settings::update)
        .middleware(Throttle::per_minute(30).bucket("reaction-settings"));
}

/// Sets of signs: their designers only, checked by each handler. Badges are for any member.
fn designing(route: &mut Router) {
    let limit = || Throttle::per_minute(30).bucket("reaction-set");
    route.get("/reaction-sets", reaction_sets::index);
    route.post("/reaction-sets", reaction_sets::store).middleware(limit());
    route.get("/reaction-sets/{id}", reaction_sets::show);
    route
        .patch("/reaction-sets/{id}", reaction_sets::update)
        .middleware(limit());
    route
        .post("/reaction-sets/{id}/items", reaction_sets::store_item)
        .middleware(limit());
    route
        .put("/reaction-sets/{id}/quick", reaction_sets::quick)
        .middleware(Throttle::per_minute(60).bucket("reaction-quick"));
    route
        .post("/reaction-sets/{id}/publication", reaction_sets::publish)
        .middleware(limit());
    route
        .post("/reaction-sets/{id}/versions", reaction_sets::store_version)
        .middleware(limit());
    route
        .post("/reaction-sets/{id}/closure", reaction_sets::close)
        .middleware(limit());
    route
        .post("/reaction-sets/{id}/assignments", reaction_sets::assign)
        .middleware(limit());
    route
        .delete("/reaction-sets/{id}/assignments/{assignment}", reaction_sets::unassign)
        .middleware(limit());
    route
        .patch("/reaction-items/{id}", reaction_items::update)
        .middleware(limit());
    route
        .delete("/reaction-items/{id}", reaction_items::destroy)
        .middleware(limit());
    route.get("/reaction-items/{id}/image", reaction_items::image);
}

fn curating(route: &mut Router) {
    let limit = || Throttle::per_minute(30).bucket("comment-curate");
    route
        .put("/comments/{id}/pin", comment_marks::pin::update)
        .middleware(limit());
    route
        .delete("/comments/{id}/pin", comment_marks::pin::destroy)
        .middleware(limit());
    route
        .put("/comments/{id}/solution", comment_marks::solution::update)
        .middleware(limit());
    route
        .delete("/comments/{id}/solution", comment_marks::solution::destroy)
        .middleware(limit());
    route
        .put("/comments/{id}/clarification", comment_marks::clarification::update)
        .middleware(limit());
    route
        .delete("/comments/{id}/clarification", comment_marks::clarification::destroy)
        .middleware(limit());
    route
        .put("/comments/{id}/editorial-note", comment_marks::editorial::update)
        .middleware(limit());
    route
        .post("/comments/{id}/justifications", comment_marks::justification::store)
        .middleware(limit());
    route
        .post("/comment-links", comment_marks::link::store)
        .middleware(limit());
    route
        .delete("/comment-links/{from}/{to}", comment_marks::link::destroy)
        .middleware(limit());
}

fn reading_posts(route: &mut Router) {
    route
        .get("/posts/shared/{token}", posts::shared)
        .middleware(Throttle::per_minute(30).bucket("shared-post"));
    // The router prefers the fixed addresses of members over this one.
    route.get("/posts/{post}", posts::show);
    route.get("/posts/{post}/embed", posts::embed);
    route.get("/posts/{post}/media/{attachment}", posts::picture);
    route.get("/posts/{post}/link-card/{kind}", post_link_cards::picture);
    route.get("/posts/{post}/history", post_life::history);
    route.get(
        "/posts/{post}/history/{number}/media/{asset}",
        post_life::history_picture,
    );
}

/// One's own posts: every id is checked against the reader.
fn writing_posts(route: &mut Router) {
    route.get("/posts", posts::index);
    route
        .get("/posts/count", posts::count)
        .middleware(Throttle::per_minute(60).bucket("post-count"));
    route.get("/posts/create", posts::create);
    route
        .post("/posts", posts::store)
        .middleware(Throttle::per_minute(60).bucket("post-save"))
        .middleware(one_at_a_time);
    route
        .post("/posts/media", posts::store_picture)
        .middleware(Throttle::per_minute(30).bucket("post-picture"));
    route
        .get("/posts/audience/preview", post_audience::preview)
        .middleware(Throttle::per_minute(60).bucket("audience-preview"));
    route.get("/posts/{post}/edit", posts::edit);
    route
        .patch("/posts/{post}", posts::update)
        .middleware(Throttle::per_minute(60).bucket("post-save"))
        .middleware(one_at_a_time);
    // The fixed addresses come before those that start with a post's own.
    route.middleware(one_at_a_time).group(scheduling_posts);
    route.group(link_cards);
    route.middleware(one_at_a_time).group(drafting_posts);
    route.group(published_posts);
    route.group(mentioning);
    route.middleware(one_at_a_time).group(voting);
    route.delete("/posts/{post}/publication", posts::unpublish);
    route.get("/posts/{post}/audience", post_audience::show);
    route
        .put("/posts/{post}/audience", post_audience::update)
        .middleware(Throttle::per_minute(30).bucket("post-audience"));
    route
        .post("/posts/{post}/share-links", post_audience::store_link)
        .middleware(Throttle::per_minute(20).bucket("share-link"));
    route.delete("/posts/{post}/share-links/{link}", post_audience::destroy_link);
}

/// Publishing later: the queue, its times and posts sent out early.
fn scheduling_posts(route: &mut Router) {
    route.get("/posts/scheduled", post_schedule::index);
    route
        .get("/posts/schedule/check", post_schedule::check)
        .middleware(Throttle::per_minute(120).bucket("schedule-check"));
    route
        .post("/posts/schedule/shift", post_schedule::shift)
        .middleware(Throttle::per_minute(20).bucket("schedule-change"));
    route.put("/posts/queue-pause", post_schedule::pause);
    route.delete("/posts/queue-pause", post_schedule::resume);
    route
        .put("/posts/{post}/schedule", post_schedule::update)
        .middleware(Throttle::per_minute(30).bucket("schedule-change"));
    route.delete("/posts/{post}/schedule", post_schedule::destroy);
    route
        .post("/posts/{post}/publication", post_schedule::store_publication)
        .middleware(Throttle::per_minute(20).bucket("schedule-change"));
    route.get("/posts/coauthoring", post_coauthors::index);
    route
        .post("/posts/{post}/coauthors", post_coauthors::store)
        .middleware(Throttle::per_minute(20).bucket("coauthor-invite"));
    route.delete("/posts/{post}/coauthors/{user}", post_coauthors::destroy);
    route.post("/posts/{post}/approval", post_coauthors::approve);
    route.delete("/posts/{post}/approval", post_coauthors::decline);
    route.put("/posts/{post}/expiry", post_expiry::update);
    route.delete("/posts/{post}/expiry", post_expiry::destroy);
}

/// The card of one of a post's addresses.
fn link_cards(route: &mut Router) {
    route.get("/posts/{post}/link-card", post_link_cards::edit);
    route
        .put("/posts/{post}/link-card", post_link_cards::update)
        .middleware(Throttle::per_minute(30).bucket("link-card"));
    route.delete("/posts/{post}/link-card", post_link_cards::destroy);
    route
        .post("/posts/{post}/link-card/cover", post_link_cards::store_cover)
        .middleware(Throttle::per_minute(20).bucket("link-card"));
    route.delete("/posts/{post}/link-card/cover", post_link_cards::destroy_cover);
    route
        .post("/posts/{post}/link-card/refresh", post_link_cards::refresh)
        .middleware(Throttle::per_minute(5).bucket("link-card-refresh"));
}

/// Unfinished posts: saving as one writes, putting aside, kept points and branches.
fn drafting_posts(route: &mut Router) {
    route.get("/posts/drafts", post_drafts::index);
    route
        .get("/posts/drafts/count", post_drafts::count)
        .middleware(Throttle::per_minute(60).bucket("draft-count"));
    route.delete("/posts/drafts/unused-pictures", post_drafts::free_unused);
    route
        .post("/posts/autosave", post_drafts::store)
        .middleware(Throttle::per_minute(120).bucket("post-autosave"));
    route
        .put("/posts/{post}/draft", post_drafts::update)
        .middleware(Throttle::per_minute(120).bucket("post-autosave"));
    route.put("/posts/{post}/shelf", post_drafts::shelve);
    route.delete("/posts/{post}/shelf", post_drafts::unshelve);
    route.get("/posts/{post}/versions", post_drafts::versions);
    route
        .post("/posts/{post}/checkpoints", post_drafts::store_point)
        .middleware(Throttle::per_minute(30).bucket("post-checkpoint"));
    route.post("/posts/{post}/checkpoints/{point}/restore", post_drafts::restore_point);
    route
        .post("/posts/{post}/branches", post_drafts::fork)
        .middleware(Throttle::per_minute(20).bucket("post-branch"));
    route.get("/posts/{post}/compare", post_drafts::compare);
    route.post("/posts/{post}/merge", post_drafts::merge);
}

/// Mentions: names offered while writing, and the answers of those mentioned.
fn mentioning(route: &mut Router) {
    route.get("/posts/mentions", post_mentions::index);
    route
        .get("/posts/mentions/suggest", post_mentions::suggest)
        .middleware(Throttle::per_minute(90).bucket("mention-suggest"));
    route
        .get("/posts/mentions/check", post_mentions::check)
        .middleware(Throttle::per_minute(60).bucket("mention-check"));
    route
        .post("/posts/{post}/mentions/{key}/consent", post_mentions::store)
        .middleware(Throttle::per_minute(30).bucket("mention-answer"));
    route
        .delete("/posts/{post}/mentions/{key}/consent", post_mentions::destroy)
        .middleware(Throttle::per_minute(30).bucket("mention-answer"));
}

/// Votes on the polls of posts, and answers put forward by voters.
fn voting(route: &mut Router) {
    route
        .put("/posts/{post}/polls/{poll}/ballot", post_polls::update)
        .middleware(Throttle::per_minute(30).bucket("poll-ballot"));
    route
        .delete("/posts/{post}/polls/{poll}/ballot", post_polls::destroy)
        .middleware(Throttle::per_minute(30).bucket("poll-ballot"));
    route
        .post("/posts/{post}/polls/{poll}/options", post_polls::store)
        .middleware(Throttle::per_minute(10).bucket("poll-option"));
    route
        .delete(
            "/posts/{post}/polls/{poll}/options/{option}",
            post_polls::destroy_option,
        )
        .middleware(Throttle::per_minute(30).bucket("poll-option-removal"));
}

/// What an author does with a post once it is out, and with deleted ones.
fn published_posts(route: &mut Router) {
    route
        .put("/posts/{post}/content", post_life::update)
        .middleware(Throttle::per_minute(30).bucket("post-edit"));
    route.put("/posts/{post}/pin", post_life::pin);
    route.delete("/posts/{post}/pin", post_life::unpin);
    route.put("/posts/{post}/pin/position", post_life::move_pin);
    route.put("/posts/{post}/archive", post_life::archive);
    route.delete("/posts/{post}/archive", post_life::unarchive);
    route.delete("/posts/{post}", post_life::destroy);
    route.post("/posts/{post}/restore", post_life::restore);
    route.delete("/posts/{post}/purge", post_life::purge);
}

/// Where the Create menu leads until publishing is built.
fn create_screens(route: &mut Router) {
    route.get("/create/post", placeholders::create_post);
    route.get("/create/story", placeholders::create_story);
    route.get("/create/photo", placeholders::create_photo);
    route.get("/create/group", placeholders::create_group);
    route.get("/create/event", placeholders::create_event);
    route.get("/create/listing", placeholders::create_listing);
}

/// Who may see what: the owner's own screen only, so no address names an account.
fn privacy_settings(route: &mut Router) {
    route.get("/settings/privacy", privacy::edit);
    route.put("/settings/privacy", privacy::update);
    route.put("/settings/privacy/defaults", privacy_posts::update);
    route.put("/settings/privacy/mentions", privacy::mentions);
    route
        .get("/settings/privacy/bulk", privacy_posts::preview)
        .middleware(Throttle::per_minute(30).bucket("privacy-bulk-preview"));
    route
        .post("/settings/privacy/bulk", privacy_posts::store)
        .middleware(Throttle::per_minute(6).bucket("privacy-bulk"));
    route
        .post("/settings/privacy/exceptions", privacy_exceptions::store)
        .middleware(Throttle::per_minute(20).bucket("privacy-exception"));
    route.delete("/settings/privacy/exceptions/{id}", privacy_exceptions::destroy);
    route
        .get("/settings/privacy/check", privacy_check::show)
        .middleware(Throttle::per_minute(20).bucket("privacy-check"));
}

/// Blocking and the list of it. No password is asked: these must be quick.
fn blocking_settings(route: &mut Router) {
    route.get("/settings/blocks", blocks::index);
    route
        .get("/settings/blocks/count", blocks::count)
        .middleware(Throttle::per_minute(60).bucket("block-count"));
    route
        .get("/settings/blocks/new", blocks::create_by_handle)
        .middleware(Throttle::per_minute(20).bucket("block-lookup"));
    route
        .get("/settings/blocks/new/{user}", blocks::create)
        .middleware(Throttle::per_minute(20).bucket("block-lookup"));
    route
        .post("/settings/blocks", blocks::store)
        .middleware(Throttle::per_minute(20).bucket("block"));
    route
        .patch("/settings/blocks/{id}", blocks::update)
        .middleware(Throttle::per_minute(30).bucket("block-change"));
    route
        .delete("/settings/blocks/{id}", blocks::destroy)
        .middleware(Throttle::per_minute(30).bucket("block-change"));
}

/// Friends, requests and what one allows about them. Every id is checked against the reader,
/// and the fixed addresses come before `{id}`.
fn friend_pages(route: &mut Router) {
    route.get("/friends", friends::index);
    route
        .get("/friends/count", friends::count)
        .middleware(Throttle::per_minute(60).bucket("friend-count"));
    route.get("/u/{handle}/friends", friends::of_profile);
    route
        .post("/friends/introductions", introductions::store)
        .middleware(Throttle::per_minute(10).bucket("introduction"));
    route
        .put("/friends/introductions/{id}", introductions::update)
        .middleware(Throttle::per_minute(30).bucket("introduction-answer"));
    route.get("/friends/requests", friend_requests::index);
    route
        .get("/friends/requests/count", friend_requests::count)
        .middleware(Throttle::per_minute(60).bucket("request-count"));
    route
        .post("/friends/requests", friend_requests::store)
        .middleware(Throttle::per_minute(30).bucket("friend-request"));
    route
        .delete("/friends/requests/{id}", friend_requests::destroy)
        .middleware(Throttle::per_minute(60).bucket("friend-answer"));
    route
        .post("/friends/requests/{id}/acceptance", friend_requests::accept)
        .middleware(Throttle::per_minute(60).bucket("friend-answer"));
    route
        .post("/friends/requests/{id}/refusal", friend_requests::refuse)
        .middleware(Throttle::per_minute(60).bucket("friend-answer"));
    route
        .put("/friends/requests/{id}/snooze", friend_requests::snooze)
        .middleware(Throttle::per_minute(60).bucket("friend-answer"));
    route
        .delete("/friends/requests/{id}/snooze", friend_requests::unsnooze)
        .middleware(Throttle::per_minute(60).bucket("friend-answer"));
    route.get("/friends/{id}", friends::show);
    route
        .delete("/friends/{id}", friends::destroy)
        .middleware(Throttle::per_minute(30).bucket("friend-change"));
    route
        .put("/friends/{id}/preferences", friends::update_preferences)
        .middleware(Throttle::per_minute(30).bucket("friend-change"));
    route.delete("/friends/{id}/reminder", friends::destroy_reminder);
    route
        .delete("/friends/{id}/reconnect", friends::destroy_reconnect)
        .middleware(Throttle::per_minute(30).bucket("friend-reconnect"));
    route.get("/settings/friends", friend_settings::edit);
    route.put("/settings/friends", friend_settings::update);
    route.delete("/settings/friends/refusals/{id}", friend_settings::destroy_refusal);
}

/// Circles belong to their owner alone: every id is checked against the reader, and the fixed
/// addresses come before `{id}`.
fn circle_pages(route: &mut Router) {
    route.get("/circles", circles::index);
    route
        .get("/circles/count", circles::count)
        .middleware(Throttle::per_minute(60).bucket("circle-count"));
    route.get("/circles/compare", circles::compare);
    route
        .post("/circles", circles::store)
        .middleware(Throttle::per_minute(20).bucket("circle-create"));
    route
        .post("/circles/combinations", circles::combine)
        .middleware(Throttle::per_minute(20).bucket("circle-create"));
    route.get("/circles/{id}", circles::show);
    route.put("/circles/{id}", circles::update);
    route.delete("/circles/{id}", circles::destroy);
    route.post("/circles/{id}/members", circles::add_members);
    route.delete("/circles/{id}/members", circles::remove_members);
    route.post("/circles/{id}/transfers", circles::transfer);
    route.post("/circles/{id}/reversal", circles::reverse);
}

/// Following: every id is checked against the reader, and the fixed addresses come first.
fn follow_pages(route: &mut Router) {
    route.get("/following", follows::index);
    route
        .get("/following/count", follows::count)
        .middleware(Throttle::per_minute(60).bucket("follow-count"));
    route
        .post("/following", follows::store)
        .middleware(Throttle::per_minute(30).bucket("follow"));
    route.delete("/following", follows::destroy_many);
    route
        .put("/following/{author}", follows::update)
        .middleware(Throttle::per_minute(30).bucket("follow-settings"));
    route.delete("/following/{author}", follows::destroy);
    route.put("/following/{author}/pause", follows::pause);
    route.delete("/following/{author}/pause", follows::resume);
    route.post("/followers/{id}/approval", follows::approve);
    route.delete("/followers/{id}", follows::remove);
    route.get("/u/{handle}/followers", follows::of_profile);
}

fn starter_set_pages(route: &mut Router) {
    route.get("/starter-sets", starter_sets::index);
    route
        .post("/starter-sets", starter_sets::store)
        .middleware(Throttle::per_minute(20).bucket("starter-set"));
    route.get("/starter-sets/{id}", starter_sets::show);
    route.put("/starter-sets/{id}", starter_sets::update);
    route.delete("/starter-sets/{id}", starter_sets::destroy);
    route
        .post("/starter-sets/{id}/follows", starter_sets::follow)
        .middleware(Throttle::per_minute(10).bucket("follow-set"));
}
