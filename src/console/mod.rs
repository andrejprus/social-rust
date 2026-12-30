mod clean_avatars;
mod dispatch_posts;
mod expire_friend_requests;
mod inspire;
mod invitations;
mod maintain_posts;
mod notifications;
mod prune_auth;
mod purge_feed;
mod purge_unverified;
mod recover_jobs;
mod recovery;
mod rollup_insights;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // The locks live in Redis, so a run that takes long is not joined by a second.
    schedule.command("inspire").hourly();
    schedule
        .command("accounts:purge-unverified")
        .daily()
        .without_overlapping();
    schedule.command("auth:prune").daily().without_overlapping();
    schedule
        .command("invitations:maintenance")
        .hourly()
        .without_overlapping();
    schedule
        .command("friends:expire-requests")
        .daily()
        .without_overlapping();
    schedule.command("posts:maintenance").hourly().without_overlapping();
    schedule.command("feed:purge").daily().without_overlapping();
    schedule
        .command("posts:dispatch-due")
        .every_minute()
        .without_overlapping();
    // Also picks up sendings whose job was lost.
    schedule
        .command("notifications:deliver")
        .every_minute()
        .without_overlapping();
    // Closes the days that have ended and catches views that were not yet counted.
    schedule
        .command("insights:rollup")
        .every_five_minutes()
        .without_overlapping();
    schedule.command("notifications:prune").daily().without_overlapping();
    schedule
        .command("jobs:recover")
        .every_five_minutes()
        .without_overlapping();
}
