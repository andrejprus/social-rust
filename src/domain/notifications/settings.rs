//! How one account wants to be told: the preset, the topics set by hand, the hours and the
//! rules about people and words.

use laravel::model::{create, update};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::NotificationSetting;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `default`, `inside` or `replies_mentions`.
    pub preset: String,
    /// Whether only answers to oneself count as replies (`direct`) or the whole thread one
    /// wrote in (`thread`).
    pub reply_scope: String,
    /// `none`, `close` or `work`: whose events are raised.
    pub priority_circle: String,
    pub hourly_limit: i64,
    pub timezone: String,
    pub quiet_enabled: bool,
    pub quiet_start: i64,
    pub quiet_end: i64,
    pub weekend_quiet_start: i64,
    pub weekend_quiet_end: i64,
    pub work_enabled: bool,
    pub work_start: i64,
    pub work_end: i64,
    pub work_quiet_start: i64,
    pub work_quiet_end: i64,
    pub close_bypasses_quiet: bool,
    pub active_only: bool,
    pub vacation_until: Option<Date>,
    #[serde(skip)]
    pub noise_dismissed_at: Option<Timestamp>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preset: "default".to_owned(),
            reply_scope: "direct".to_owned(),
            priority_circle: "close".to_owned(),
            hourly_limit: 10,
            timezone: "UTC".to_owned(),
            quiet_enabled: false,
            quiet_start: 22 * 60,
            quiet_end: 7 * 60,
            weekend_quiet_start: 23 * 60,
            weekend_quiet_end: 9 * 60,
            work_enabled: false,
            work_start: 9 * 60,
            work_end: 17 * 60,
            work_quiet_start: 19 * 60,
            work_quiet_end: 8 * 60,
            close_bypasses_quiet: true,
            active_only: false,
            vacation_until: None,
            noise_dismissed_at: None,
        }
    }
}

impl From<NotificationSetting> for Settings {
    fn from(row: NotificationSetting) -> Self {
        Self {
            preset: row.preset,
            reply_scope: row.reply_scope,
            priority_circle: row.priority_circle,
            hourly_limit: row.hourly_limit,
            timezone: row.timezone,
            quiet_enabled: row.quiet_enabled,
            quiet_start: row.quiet_start,
            quiet_end: row.quiet_end,
            weekend_quiet_start: row.weekend_quiet_start,
            weekend_quiet_end: row.weekend_quiet_end,
            work_enabled: row.work_enabled,
            work_start: row.work_start,
            work_end: row.work_end,
            work_quiet_start: row.work_quiet_start,
            work_quiet_end: row.work_quiet_end,
            close_bypasses_quiet: row.close_bypasses_quiet,
            active_only: row.active_only,
            vacation_until: row.vacation_until,
            noise_dismissed_at: row.noise_dismissed_at,
        }
    }
}

pub async fn row(user: u64) -> laravel::Result<Option<NotificationSetting>> {
    NotificationSetting::first_where(NotificationSetting::user_id.eq(user)).await
}

pub async fn of(user: u64) -> laravel::Result<Settings> {
    Ok(row(user).await?.map(Settings::from).unwrap_or_default())
}

/// Stores the whole of it, making the row on the first change.
pub async fn save(user: u64, settings: Settings) -> laravel::Result<()> {
    let existing = match row(user).await? {
        Some(existing) => existing,
        None => {
            create!(NotificationSetting {
                user_id: user,
                preset: "default",
                reply_scope: "direct",
                priority_circle: "close",
                hourly_limit: 10_i64,
                timezone: "UTC",
                quiet_enabled: false,
                quiet_start: 0_i64,
                quiet_end: 0_i64,
                weekend_quiet_start: 0_i64,
                weekend_quiet_end: 0_i64,
                work_enabled: false,
                work_start: 0_i64,
                work_end: 0_i64,
                work_quiet_start: 0_i64,
                work_quiet_end: 0_i64,
                close_bypasses_quiet: true,
                active_only: false,
            })
            .await?
        }
    };
    let mut row = existing;
    update!(row {
        preset: settings.preset,
        reply_scope: settings.reply_scope,
        priority_circle: settings.priority_circle,
        hourly_limit: settings.hourly_limit,
        timezone: settings.timezone,
        quiet_enabled: settings.quiet_enabled,
        quiet_start: settings.quiet_start,
        quiet_end: settings.quiet_end,
        weekend_quiet_start: settings.weekend_quiet_start,
        weekend_quiet_end: settings.weekend_quiet_end,
        work_enabled: settings.work_enabled,
        work_start: settings.work_start,
        work_end: settings.work_end,
        work_quiet_start: settings.work_quiet_start,
        work_quiet_end: settings.work_quiet_end,
        close_bypasses_quiet: settings.close_bypasses_quiet,
        active_only: settings.active_only,
        vacation_until: settings.vacation_until,
        noise_dismissed_at: settings.noise_dismissed_at,
    })
    .await?;

    Ok(())
}
