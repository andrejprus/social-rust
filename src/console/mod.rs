mod dispatch_posts;
mod expire_friend_requests;
mod inspire;
mod maintain_posts;
mod purge_feed;
mod purge_unverified;
mod recovery;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("accounts:purge-unverified").daily();
    schedule.command("friends:expire-requests").daily();
    schedule.command("posts:maintenance").hourly();
    schedule.command("feed:purge").daily();
    schedule
        .command("posts:dispatch-due")
        .every_minute()
        .without_overlapping();
}
