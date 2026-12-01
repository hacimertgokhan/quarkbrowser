//! The consistency checker — the essence of anti-detect.
//!
//! Modern fingerprint detectors look not at individual values but at the
//! **contradictions between them**: a browser that claims to be "mobile" but has
//! no touch points, carries a Windows UA but reports an Apple GPU, or announces
//! the Istanbul timezone while leaving through a German IP is flagged instantly.
//! This module catches those contradictions *before* the sites do.

use crate::device::Os;
use crate::fingerprint::Fingerprint;
use crate::profile::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Almost certain detection — must be fixed.
    Error,
    /// Suspicious but possible depending on context.
    Warn,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub severity: Severity,
    pub field: String,
    pub message: String,
}

impl Issue {
    fn error(field: &str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            field: field.into(),
            message: message.into(),
        }
    }
    fn warn(field: &str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warn,
            field: field.into(),
            message: message.into(),
        }
    }
}

/// Internal consistency of the fingerprint alone.
pub fn check_fingerprint(fp: &Fingerprint) -> Vec<Issue> {
    let mut out = Vec::new();
    let n = &fp.navigator;

    if n.hardware_concurrency != fp.hardware.cpu_cores {
        out.push(Issue::error(
            "hardware.cpuCores",
            format!(
                "navigator.hardwareConcurrency ({}) does not match hardware.cpuCores ({})",
                n.hardware_concurrency, fp.hardware.cpu_cores
            ),
        ));
    }
    if n.device_memory != fp.hardware.memory_gb {
        out.push(Issue::error(
            "hardware.memoryGb",
            format!(
                "navigator.deviceMemory ({}) does not match hardware.memoryGb ({})",
                n.device_memory, fp.hardware.memory_gb
            ),
        ));
    }

    // "Mobile" in the UA vs the ua_mobile flag.
    let ua_says_mobile = n.user_agent.contains("Mobile");
    if ua_says_mobile != n.ua_mobile {
        out.push(Issue::error(
            "navigator.uaMobile",
            "the User-Agent string contradicts the uaMobile flag",
        ));
    }
    if n.ua_mobile && n.max_touch_points == 0 {
        out.push(Issue::error(
            "navigator.maxTouchPoints",
            "a mobile device cannot have maxTouchPoints == 0",
        ));
    }
    if !n.ua_mobile && n.max_touch_points != 0 {
        out.push(Issue::warn(
            "navigator.maxTouchPoints",
            "touch points are unexpected on a desktop device",
        ));
    }

    // UA <-> platform consistency.
    if let Some(os) = infer_os(&n.ua_platform) {
        let expected_platform = os.navigator_platform(n.ua_architecture == "arm");
        if n.platform != expected_platform && os != Os::Linux {
            out.push(Issue::warn(
                "navigator.platform",
                format!(
                    "navigator.platform ('{}') is atypical for uaPlatform ('{}') (expected ~'{}')",
                    n.platform, n.ua_platform, expected_platform
                ),
            ));
        }
        // WebGL vendor vs OS.
        let renderer = fp.webgl.renderer.to_ascii_lowercase();
        let is_apple_gpu = renderer.contains("apple");
        if is_apple_gpu && !matches!(os, Os::MacOs | Os::Ios) {
            out.push(Issue::error(
                "webgl.renderer",
                "an Apple GPU can only appear on macOS/iOS",
            ));
        }
        if matches!(os, Os::MacOs) && !is_apple_gpu {
            out.push(Issue::warn(
                "webgl.renderer",
                "a non-Apple GPU is unexpected on macOS",
            ));
        }
    }

    // Chrome version in the UA vs uaFullVersion.
    if !n
        .user_agent
        .contains(&format!("Chrome/{}", n.ua_full_version))
        && !n
            .user_agent
            .contains(&format!("CriOS/{}", n.ua_full_version))
    {
        out.push(Issue::warn(
            "navigator.uaFullVersion",
            "the Chrome version in the User-Agent does not match uaFullVersion",
        ));
    }

    // Screen sanity.
    if fp.screen.avail_width > fp.screen.width || fp.screen.avail_height > fp.screen.height {
        out.push(Issue::error(
            "screen.avail",
            "availWidth/Height cannot exceed width/height",
        ));
    }

    out
}

/// Fingerprint + geography + proxy: full profile consistency.
pub fn check_profile(p: &Profile) -> Vec<Issue> {
    let mut out = check_fingerprint(&p.fingerprint);
    let n = &p.fingerprint.navigator;

    // Language <-> geography.
    if !n.language.eq_ignore_ascii_case(&p.geo.locale) {
        out.push(Issue::error(
            "navigator.language",
            format!(
                "navigator.language ('{}') must match geo.locale ('{}')",
                n.language, p.geo.locale
            ),
        ));
    }
    if n.languages != p.geo.languages {
        out.push(Issue::warn(
            "navigator.languages",
            "navigator.languages is not identical to geo.languages",
        ));
    }
    if !p.geo.locale_matches_languages() {
        out.push(Issue::warn(
            "geo.languages",
            "geo.locale does not match geo.languages[0]",
        ));
    }
    if !p.geo.timezone_matches_country() {
        out.push(Issue::error(
            "geo.timezone",
            format!(
                "timezone ('{}') is inconsistent with country ('{}')",
                p.geo.timezone, p.geo.country
            ),
        ));
    }

    // Timezone / IP (proxy) match — the most critical rule.
    if let Some(proxy) = &p.proxy {
        if let Some(expected) = &proxy.expected_geo {
            if expected.timezone != p.geo.timezone {
                out.push(Issue::error(
                    "proxy.expectedGeo.timezone",
                    format!(
                        "the proxy geography's timezone ('{}') does not match the profile timezone ('{}') — IP/timezone contradiction",
                        expected.timezone, p.geo.timezone
                    ),
                ));
            }
            if !expected.country.eq_ignore_ascii_case(&p.geo.country) {
                out.push(Issue::error(
                    "proxy.expectedGeo.country",
                    format!(
                        "the proxy country ('{}') does not match the profile country ('{}')",
                        expected.country, p.geo.country
                    ),
                ));
            }
        }
    }

    out
}

/// Is the profile valid (no `Error`s)?
pub fn is_valid(p: &Profile) -> bool {
    !check_profile(p)
        .iter()
        .any(|i| i.severity == Severity::Error)
}

fn infer_os(ua_platform: &str) -> Option<Os> {
    match ua_platform {
        "Windows" => Some(Os::Windows),
        "macOS" => Some(Os::MacOs),
        "Linux" => Some(Os::Linux),
        "Android" => Some(Os::Android),
        "iOS" => Some(Os::Ios),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceKind;
    use crate::generate;
    use crate::geo::Geo;

    #[test]
    fn generated_profiles_are_valid() {
        for (os, kind) in [
            (Os::Windows, DeviceKind::Desktop),
            (Os::MacOs, DeviceKind::Desktop),
            (Os::Android, DeviceKind::Mobile),
        ] {
            let geo = Geo::istanbul();
            let p = generate::profile("t", os, kind, geo, 99);
            assert!(
                is_valid(&p),
                "{os:?}/{kind:?} should be valid: {:?}",
                check_profile(&p)
            );
        }
    }

    #[test]
    fn catches_cpu_mismatch() {
        let mut p = generate::profile("t", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 1);
        p.fingerprint.hardware.cpu_cores = p.fingerprint.navigator.hardware_concurrency + 1;
        assert!(!is_valid(&p));
    }

    #[test]
    fn catches_apple_gpu_on_windows() {
        let mut p = generate::profile("t", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 1);
        p.fingerprint.webgl.renderer = "ANGLE (Apple, Apple M2)".into();
        assert!(check_fingerprint(&p.fingerprint)
            .iter()
            .any(|i| i.field == "webgl.renderer" && i.severity == Severity::Error));
    }

    #[test]
    fn catches_timezone_ip_mismatch() {
        use crate::proxy::{Proxy, ProxyScheme};
        // Istanbul profile but the proxy exits from Germany.
        let mut p = generate::profile("t", Os::Windows, DeviceKind::Desktop, Geo::istanbul(), 1);
        p.proxy = Some(Proxy {
            scheme: ProxyScheme::Socks5,
            host: "1.2.3.4".into(),
            port: 1080,
            username: None,
            password: None,
            expected_geo: Some(Geo::frankfurt()),
        });
        assert!(p.geo_conflicts_with_proxy());
        assert!(!is_valid(&p));
    }
}
