//! Network policy: bandwidth throttling, request rate limiting, WebRTC leak
//! protection, and resource blocking for bandwidth savings.

use serde::{Deserialize, Serialize};

/// Preferred IP version for connections. Pinning this avoids a class of leaks
/// where the proxy carries IPv4 but the browser quietly reaches a site over a
/// native IPv6 route (or vice-versa), exposing the real address.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IpVersion {
    /// Allow both (Happy Eyeballs) — the Chromium default.
    Dual,
    /// Prefer/force IPv4.
    V4,
    /// Prefer/force IPv6.
    V6,
}

/// How we handle WebRTC leaking the real (local/public) IP.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WebRtcPolicy {
    /// Chromium default (leak risk).
    Default,
    /// Disable non-proxied UDP — prevents local IP leaks (recommended).
    DisableNonProxiedUdp,
    /// Disable WebRTC entirely.
    DisableAll,
}

impl WebRtcPolicy {
    /// The Chromium `--force-webrtc-ip-handling-policy` value (if any).
    pub fn ip_handling_flag(&self) -> Option<&'static str> {
        match self {
            WebRtcPolicy::Default => None,
            WebRtcPolicy::DisableNonProxiedUdp => Some("disable_non_proxied_udp"),
            WebRtcPolicy::DisableAll => Some("disable_non_proxied_udp"),
        }
    }
}

/// Throttling for CDP `Network.emulateNetworkConditions`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Throttle {
    /// Download speed (bytes/second); 0 = unlimited.
    pub download_bps: u64,
    /// Upload speed (bytes/second); 0 = unlimited.
    pub upload_bps: u64,
    /// Extra latency (ms).
    pub latency_ms: u32,
}

impl Throttle {
    /// Roughly "fast 3G" — a human, slow connection.
    pub fn fast_3g() -> Self {
        Self {
            download_bps: 180_000,
            upload_bps: 84_000,
            latency_ms: 160,
        }
    }
}

/// Per-domain request rate limit (a coarse client-side politeness limit).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RateLimit {
    pub max_requests: u32,
    pub per_window_ms: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NetworkPolicy {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub throttle: Option<Throttle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit: Option<RateLimit>,
    pub webrtc: WebRtcPolicy,
    /// Preferred IP version (IPv4/IPv6/dual).
    #[serde(default = "default_ip_version")]
    pub ip_version: IpVersion,
    /// Resource types to block (CDP `Network.setBlockedURLs` / request type),
    /// e.g. ["image", "media", "font"] — saves bandwidth and reduces exposure.
    #[serde(default)]
    pub block_resource_types: Vec<String>,
    /// Force offline mode.
    #[serde(default)]
    pub offline: bool,
}

fn default_ip_version() -> IpVersion {
    IpVersion::Dual
}

impl Default for NetworkPolicy {
    fn default() -> Self {
        Self {
            throttle: None,
            rate_limit: None,
            // Privacy-first default: block local IP leaks from the start.
            webrtc: WebRtcPolicy::DisableNonProxiedUdp,
            ip_version: IpVersion::Dual,
            block_resource_types: Vec::new(),
            offline: false,
        }
    }
}
