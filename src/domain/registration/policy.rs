//! The rules a new account is held to: whether it may be made at all, and from what age.

use laravel::time::ToSpan;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use laravel::validation::{Field, RuleError, ValidationRule};

use crate::config::registration::RegistrationConfig;

/// The oldest birth year taken for a real one.
pub const EARLIEST_BIRTH_YEAR: i16 = 1900;

/// The age rule in force.
#[derive(Debug, Clone)]
pub struct AgeRule {
    pub minimum: u8,
    pub zone: TimeZone,
    pub zone_name: String,
    pub leap_day_is_march_first: bool,
}

/// `None` when the threshold or the time zone is missing, which closes registration.
pub fn age_rule() -> Option<AgeRule> {
    let config = laravel::config();
    let config = config.section::<RegistrationConfig>();
    let (Some(minimum), Ok(zone)) = (config.minimum_age, TimeZone::get(&config.age_timezone)) else {
        tracing::warn!(
            minimum_age = config.minimum_age.is_some(),
            "the age rule of registration is not configured"
        );
        return None;
    };

    Some(AgeRule {
        minimum,
        zone,
        zone_name: config.age_timezone.clone(),
        leap_day_is_march_first: config.leap_day_is_march_first,
    })
}

impl AgeRule {
    /// Today's date where the rule applies, on the application's clock.
    pub fn today(&self) -> Date {
        laravel::now().with_time_zone(self.zone.clone()).date()
    }

    /// The day someone born on `born` reaches the threshold.
    pub fn eligible_on(&self, born: Date) -> Option<Date> {
        let year = born.year().checked_add(i16::from(self.minimum))?;

        Date::new(year, born.month(), born.day()).ok().or_else(|| {
            // Only 29 February has no such day.
            if self.leap_day_is_march_first {
                Date::new(year, 3, 1).ok()
            } else {
                Date::new(year, 2, 28).ok()
            }
        })
    }

    pub fn allows(&self, born: Date, today: Date) -> bool {
        self.eligible_on(born).is_some_and(|reached| reached <= today)
    }

    /// The latest birth date accepted on `today`, for the calendar.
    pub fn latest_birth_date(&self, today: Date) -> Date {
        let mut latest = today.saturating_sub(i16::from(self.minimum).years());
        while !self.allows(latest, today) {
            let Ok(before) = latest.yesterday() else { break };
            latest = before;
        }
        while let Ok(after) = latest.tomorrow() {
            if !self.allows(after, today) {
                break;
            }
            latest = after;
        }

        latest
    }

    /// Names the rule as it is shown, so that a form filled under another one is noticed.
    pub fn version(&self) -> String {
        format!(
            "{}:{}:{}",
            self.minimum,
            self.zone_name,
            if self.leap_day_is_march_first { "03-01" } else { "02-28" }
        )
    }
}

/// Reads exactly `YYYY-MM-DD`, a day that exists.
pub fn parse_birth_date(typed: &str) -> Result<Date, BirthDateError> {
    let shaped = typed.len() == 10
        && typed.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return Err(BirthDateError::Format);
    }

    typed.parse().map_err(|_| BirthDateError::NoSuchDay)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BirthDateError {
    Required,
    Format,
    NoSuchDay,
    Future,
    TooEarly,
    TooYoung(u8),
    /// The rule itself is missing.
    Unavailable,
}

impl BirthDateError {
    pub fn message(self) -> String {
        match self {
            Self::Required => laravel::lang::get!("registration.birth_date_required"),
            Self::Format => laravel::lang::get!("registration.birth_date_format"),
            Self::NoSuchDay => laravel::lang::get!("registration.birth_date_no_such_day"),
            Self::Future => laravel::lang::get!("registration.birth_date_future"),
            Self::TooEarly => laravel::lang::get!("validation_rule.birth_date_too_early"),
            Self::TooYoung(age) => laravel::lang::choice!(
                age,
                "registration.birth_date_too_young",
                "registration.birth_date_too_young",
                age = age
            ),
            Self::Unavailable => laravel::lang::get!("registration.unavailable"),
        }
    }
}

/// The age rule applied to what was typed.
pub fn check_birth_date(typed: &str) -> Result<Date, BirthDateError> {
    if typed.is_empty() {
        return Err(BirthDateError::Required);
    }
    let born = parse_birth_date(typed)?;
    let rule = age_rule().ok_or(BirthDateError::Unavailable)?;
    // Read once, so a submission at midnight is judged by one day.
    let today = rule.today();
    if born > today {
        return Err(BirthDateError::Future);
    }
    if born.year() < EARLIEST_BIRTH_YEAR {
        return Err(BirthDateError::TooEarly);
    }
    if !rule.allows(born, today) {
        return Err(BirthDateError::TooYoung(rule.minimum));
    }

    Ok(born)
}

/// The rule of every form that takes a birth date.
pub struct BirthDate;

impl ValidationRule for BirthDate {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(typed) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };
        match check_birth_date(typed) {
            Ok(_) => Ok(()),
            Err(error) => Err(field.reject(error.message())),
        }
    }
}
