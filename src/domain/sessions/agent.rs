//! What a session shows of where it came from: the kind of browser and system, and a network
//! address with its end hidden. Nothing else of either is kept.

use std::net::IpAddr;

/// The browser, as a key of `session.browser.*`.
pub fn browser(agent: &str) -> &'static str {
    let has = |mark: &str| agent.contains(mark);
    // Most browsers also name the ones they grew out of, so the order matters.
    if has("Edg/") || has("EdgA/") || has("EdgiOS/") {
        "edge"
    } else if has("OPR/") || has("Opera") {
        "opera"
    } else if has("SamsungBrowser/") {
        "samsung"
    } else if has("Firefox/") || has("FxiOS/") {
        "firefox"
    } else if has("Chrome/") || has("CriOS/") || has("Chromium/") {
        "chrome"
    } else if has("Safari/") && has("Version/") {
        "safari"
    } else {
        "other"
    }
}

/// The operating system, as a key of `session.os.*`.
pub fn os(agent: &str) -> &'static str {
    let has = |mark: &str| agent.contains(mark);
    if has("iPhone") || has("iPad") || has("iPod") {
        "ios"
    } else if has("Android") {
        "android"
    } else if has("Windows") {
        "windows"
    } else if has("CrOS") {
        "chromeos"
    } else if has("Macintosh") || has("Mac OS X") {
        "macos"
    } else if has("Linux") || has("X11") {
        "linux"
    } else {
        "other"
    }
}

/// The first half of an IPv4 address, or the first three groups of an IPv6 one.
pub fn mask(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            format!("{a}.{b}.*.*")
        }
        IpAddr::V6(ip) => {
            let [a, b, c, ..] = ip.segments();
            format!("{a:x}:{b:x}:{c:x}:*")
        }
    }
}
