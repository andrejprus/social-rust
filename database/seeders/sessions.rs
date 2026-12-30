//! Two sign-ins per demo account: one open, one ended with its reason.

use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::models::{DeviceSession, LoginDevice};

const BROWSERS: [(&str, &str, &str); 5] = [
    ("firefox", "macos", "Vilnius region"),
    ("chrome", "windows", "Kaunas region"),
    ("safari", "ios", "Klaipeda region"),
    ("chrome", "android", "Siauliai region"),
    ("edge", "linux", "Panevezys region"),
];

pub(super) async fn demo(user: u64, number: usize) -> laravel::Result<()> {
    let Some(device) = LoginDevice::first_where(LoginDevice::user_id.eq(user)).await? else {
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

    for (slot, device, ended) in [
        ("open", device.device.clone(), None),
        ("ended", format!("demoended{number:031}"), Some("logout")),
    ] {
        let public_id = format!("demo-session-{slot}-{number:013}");
        let (browser, os, region) = BROWSERS[(number + usize::from(ended.is_some())) % BROWSERS.len()];
        let mut row = match DeviceSession::first_where(DeviceSession::public_id.eq(&public_id)).await? {
            Some(row) => row,
            None => {
                create!(DeviceSession {
                    public_id: public_id,
                    user_id: user,
                    device: device,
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
            last_active_at: now - (number as i64).hours(),
            expires_at: now + (24 * 30).hours(),
            revoked_at: ended.map(|_| now - 24.hours()),
            revoked_reason: ended.map(str::to_owned),
        })
        .await?;
    }

    Ok(())
}
