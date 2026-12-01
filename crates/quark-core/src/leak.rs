//! Leak auditing — the contradictions that betray a proxied browser.
//!
//! Getting the fingerprint right is only half the job. The *network* can still
//! give you away:
//!
//! - **Dual-stack (IPv4 + IPv6).** If the browser keeps a native IPv6 route while
//!   the proxy only carries IPv4, some sites see the proxy's IPv4 and IPv6-capable
//!   sites see your *real* IPv6 — two different addresses, often two different
//!   providers. Pin the stack to IPv4 (or ensure the proxy carries both).
//! - **WebRTC.** With the default policy, WebRTC enumerates local/public candidates
//!   over UDP and leaks the real IP straight past the proxy.
//! - **Timezone / IP mismatch.** Covered by [`crate::consistency`]; repeated here
//!   as a leak because it is one.
//!
//! This module audits a [`Profile`] *statically* (no network). The live check that
//! actually reads the browser's public v4/v6 addresses lives in `quark-launch`.

use crate::network::{IpVersion, WebRtcPolicy};
use crate::profile::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeakSeverity {
    High,
    Medium,
    Low,
}

#[derive(Clone, Debug)]
pub struct LeakRisk {
    pub severity: LeakSeverity,
    pub kind: &'static str,
    pub message: String,
    pub recommendation: String,
}

impl LeakRisk {
    fn new(
        severity: LeakSeverity,
        kind: &'static str,
        message: impl Into<String>,
        rec: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            kind,
            message: message.into(),
            recommendation: rec.into(),
        }
    }
}

/// Statically audit a profile for network-level leak risks.
pub fn audit(p: &Profile) -> Vec<LeakRisk> {
    let mut out = Vec::new();
    let has_proxy = p.proxy.is_some();

    // WebRTC leaking past the proxy.
    if has_proxy && p.network.webrtc == WebRtcPolicy::Default {
        out.push(LeakRisk::new(
            LeakSeverity::High,
            "webrtc",
            "a proxy is set but WebRTC uses the default policy — it will expose your real IP over UDP",
            "set network.webrtc to \"disable-non-proxied-udp\" (or \"disable-all\")",
        ));
    }

    // Dual-stack leak.
    if has_proxy && p.network.ip_version == IpVersion::Dual {
        let proxy_v6 = p.proxy.as_ref().map(|x| x.is_ipv6()).unwrap_or(false);
        out.push(LeakRisk::new(
            LeakSeverity::Medium,
            "dual-stack",
            if proxy_v6 {
                "dual-stack is on with an IPv6 proxy — IPv4-only sites may see your real IPv4 address"
            } else {
                "dual-stack is on with an IPv4 proxy — IPv6-capable sites may see your real IPv6 address (a different exit/provider)"
            },
            "set network.ipVersion to \"v4\" (or \"v6\") to present a single stack, and route all traffic through the proxy",
        ));
    }

    // IP-version vs proxy family mismatch.
    if let Some(proxy) = &p.proxy {
        match p.network.ip_version {
            IpVersion::V6 if !proxy.is_ipv6() => out.push(LeakRisk::new(
                LeakSeverity::Medium,
                "ip-version-mismatch",
                "ipVersion is v6 but the proxy host is IPv4",
                "use an IPv6 proxy or set ipVersion to \"v4\"",
            )),
            IpVersion::V4 if proxy.is_ipv6() => out.push(LeakRisk::new(
                LeakSeverity::Medium,
                "ip-version-mismatch",
                "ipVersion is v4 but the proxy host is IPv6",
                "use an IPv4 proxy or set ipVersion to \"v6\"",
            )),
            _ => {}
        }
    }

    // Single-stack cannot be guaranteed at the browser level without a proxy.
    if !has_proxy && p.network.ip_version != IpVersion::Dual {
        out.push(LeakRisk::new(
            LeakSeverity::Low,
            "no-proxy-single-stack",
            "ipVersion pins a single stack but there is no proxy to route through",
            "add a proxy; the browser alone cannot fully suppress the other stack",
        ));
    }

    // Timezone/IP contradiction is also a leak.
    if p.geo_conflicts_with_proxy() {
        out.push(LeakRisk::new(
            LeakSeverity::High,
            "timezone-ip",
            "the profile timezone/country does not match the proxy's expected geography",
            "align geo.timezone/geo.country with the proxy exit, or fix the proxy's expectedGeo",
        ));
    }

    out
}

/// Highest severity present, if any.
pub fn worst(risks: &[LeakRisk]) -> Option<LeakSeverity> {
    risks.iter().map(|r| r.severity).min_by_key(|s| match s {
        LeakSeverity::High => 0,
        LeakSeverity::Medium => 1,
        LeakSeverity::Low => 2,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceKind, Os};
    use crate::generate;
    use crate::geo::Geo;
    use crate::network::WebRtcPolicy;
    use crate::proxy::{Proxy, ProxyScheme};

    fn with_proxy(scheme: ProxyScheme, host: &str) -> Profile {
        let mut p = generate::profile("t", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 1);
        p.proxy = Some(Proxy {
            scheme,
            host: host.into(),
            port: 8080,
            username: None,
            password: None,
            expected_geo: Some(Geo::frankfurt()),
        });
        p
    }

    #[test]
    fn flags_webrtc_default_with_proxy() {
        let mut p = with_proxy(ProxyScheme::Http, "1.2.3.4");
        p.network.webrtc = WebRtcPolicy::Default;
        assert!(audit(&p)
            .iter()
            .any(|r| r.kind == "webrtc" && r.severity == LeakSeverity::High));
    }

    #[test]
    fn flags_dual_stack_with_ipv4_proxy() {
        let p = with_proxy(ProxyScheme::Socks5, "1.2.3.4"); // ip_version defaults to Dual
        assert!(audit(&p).iter().any(|r| r.kind == "dual-stack"));
    }

    #[test]
    fn clean_profile_with_v4_and_safe_webrtc() {
        let mut p = with_proxy(ProxyScheme::Socks5, "1.2.3.4");
        p.network.ip_version = IpVersion::V4;
        p.network.webrtc = WebRtcPolicy::DisableNonProxiedUdp;
        let risks = audit(&p);
        assert!(risks.is_empty(), "expected no risks, got {risks:?}");
    }
}
