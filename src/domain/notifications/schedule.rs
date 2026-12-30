//! When an alert may leave the portal: after quiet hours, work hours and a holiday. The list
//! inside the portal is never held back.

use laravel::time::Weekday;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan, ZonedDateTime as Zoned};

use super::settings::Settings;

/// How the one who caused the event is known to the reader.
#[derive(Clone, Copy, Debug, Default)]
pub struct Who {
    pub close: bool,
    pub work: bool,
}

/// A day, in minutes.
const DAY: i64 = 24 * 60;

fn at(date: Date, minute: i64, zone: &str) -> Option<Timestamp> {
    let minute = minute.clamp(0, DAY - 1);
    let hour = i8::try_from(minute / 60).ok()?;
    let rest = i8::try_from(minute % 60).ok()?;

    Some(date.at(hour, rest, 0, 0).in_tz(zone).ok()?.timestamp())
}

fn weekend(date: Date) -> bool {
    matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
}

/// The end of the window of `day` that holds `local`, if it does. A window that starts later
/// than it ends runs past midnight; one that starts when it ends is empty.
fn held_until(local: &Zoned, day: Date, start: i64, end: i64, zone: &str) -> Option<Timestamp> {
    if start == end {
        return None;
    }
    let from = at(day, start, zone)?;
    let last = if start < end {
        day
    } else {
        day.checked_add(1.day()).ok()?
    };
    let until = at(last, end, zone)?;
    let now = local.timestamp();

    (now >= from && now < until).then_some(until)
}

/// The window that holds `now` back, if one does, as the moment it ends.
fn holding(settings: &Settings, local: &Zoned, who: Who) -> Option<Timestamp> {
    let zone = settings.timezone.as_str();
    let today = local.date();
    if let Some(last) = settings.vacation_until.filter(|last| today <= *last) {
        return at(last.checked_add(1.day()).ok()?, 0, zone);
    }
    if who.close && settings.close_bypasses_quiet {
        return None;
    }
    if settings.quiet_enabled {
        // A night belongs to the day it starts on, so yesterday's may still run.
        for day in [today.checked_sub(1.day()).ok()?, today] {
            let (start, end) = match () {
                () if who.work => (settings.work_quiet_start, settings.work_quiet_end),
                () if weekend(day) => (settings.weekend_quiet_start, settings.weekend_quiet_end),
                () => (settings.quiet_start, settings.quiet_end),
            };
            if let Some(until) = held_until(local, day, start, end, zone) {
                return Some(until);
            }
        }
    }
    if settings.work_enabled && !who.work {
        for day in [today.checked_sub(1.day()).ok()?, today] {
            if weekend(day) {
                continue;
            }
            if let Some(until) = held_until(local, day, settings.work_start, settings.work_end, zone) {
                return Some(until);
            }
        }
    }

    None
}

/// `now` itself when nothing holds it back.
pub fn next_allowed(settings: &Settings, now: Timestamp, who: Who) -> Timestamp {
    let mut moment = now;
    // One window may end inside the next: a night that ends inside working hours.
    for _ in 0..8 {
        let Ok(local) = moment.in_tz(&settings.timezone) else {
            return moment;
        };
        match holding(settings, &local, who) {
            Some(until) if until > moment => moment = until,
            _ => break,
        }
    }

    moment
}
