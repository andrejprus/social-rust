//! Two sign-ins per demo account: one open, one ended with its reason, each with the record of
//! the sign-in that made it.

use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::models::{DeviceSession, LoginDevice, LoginEvent};

const BROWSERS: [(&str, &str, &str); 5] = [
    ("firefox", "macos", "Vilnius region"),
    ("chrome", "windows", "Kaunas region"),
    ("safari", "ios", "Klaipeda region"),
    ("chrome", "android", "Siauliai region"),
    ("edge", "linux", "Panevezys region"),
];

pub(super) async fn demo(user: u64, number: usize) -> laravel::Result<()> {
    let Some(mut device) = LoginDevice::first_where(LoginDevice::user_id.eq(user)).await? else {
        return Ok(());
    };
    let now = laravel::now().timestamp();
    update!(
        LoginDevice::query()
            .filter(LoginDevice::user_id.eq(user))
            .filter(LoginDevice::signed_in_at.is_null()) {
            signed_in_at: Some(now),
        }
    )
    .await?;

    let mut first = None;
    // The older one first, which is the one that brought the browser.
    for (slot, identifier, hours, cookie, ended) in [
        ("ended", "handle", 25, format!("demoended{number:031}"), Some("logout")),
        ("open", "email", number as i64, device.device.clone(), None),
    ] {
        let at = now - hours.hours();
        let attempt = format!("demo-attempt-{slot}-{number:013}");
        let mut event = match LoginEvent::first_where(LoginEvent::attempt_id.eq(&attempt)).await? {
            Some(event) => event,
            None => {
                create!(LoginEvent {
                    attempt_id: attempt,
                    user_id: user,
                    completed_at: at,
                    kind: "password",
                    scope: "member",
                })
                .await?
            }
        };
        update!(event {
            completed_at: at,
            identifier_kind: Some(identifier.to_owned()),
            login_device_id: Some(device.id),
            series_mark: Some(at.as_microsecond()),
        })
        .await?;
        first.get_or_insert(event.id);

        let public_id = format!("demo-session-{slot}-{number:013}");
        let (browser, os, region) = BROWSERS[(number + usize::from(ended.is_some())) % BROWSERS.len()];
        let mut row = match DeviceSession::first_where(DeviceSession::public_id.eq(&public_id)).await? {
            Some(row) => row,
            None => {
                create!(DeviceSession {
                    public_id: public_id,
                    user_id: user,
                    device: cookie,
                    browser: browser,
                    os: os,
                    region: Some(region.to_owned()),
                    ip_masked: "198.51.*.*",
                    remembered: ended.is_none(),
                    pending: false,
                    last_active_at: now,
                    expires_at: now,
                })
                .await?
            }
        };
        // Running again brings the open one up to date, so that it is still open.
        update!(row {
            login_event_id: Some(event.id),
            scope: Some("member".to_owned()),
            last_active_at: now - (number as i64).hours(),
            expires_at: now + (24 * 30).hours(),
            revoked_at: ended.map(|_| now - 24.hours()),
            revoked_reason: ended.map(str::to_owned),
        })
        .await?;
    }
    update!(device {
        first_login_event_id: first,
        last_seen_at: Some(now - (number as i64).hours()),
    })
    .await?;

    Ok(())
}
