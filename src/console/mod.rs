mod inspire;
mod purge_unverified;
mod recovery;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("accounts:purge-unverified").daily();
}
