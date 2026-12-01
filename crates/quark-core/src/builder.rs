//! An ergonomic, fluent builder for profiles — the easy path for automation.
//!
//! ```
//! use quark_core::{ProfileBuilder, DeviceKind, Os, WebRtcPolicy, IpVersion};
//! use quark_core::behavior::Behavior;
//!
//! let profile = ProfileBuilder::new(Os::Windows, DeviceKind::Desktop)
//!     .name("worker-01")
//!     .country("DE")
//!     .seed(42)
//!     .webrtc(WebRtcPolicy::DisableNonProxiedUdp) // one-line WebRTC control
//!     .ip_version(IpVersion::V4)                  // avoid the dual-stack leak
//!     .behavior(Behavior::fast_human())
//!     .start_url("https://example.com")
//!     .build();
//! assert!(profile.proxy.is_none());
//! ```

use crate::behavior::Behavior;
use crate::device::{DeviceKind, Os};
use crate::generate;
use crate::geo::Geo;
use crate::network::{IpVersion, NetworkPolicy, RateLimit, Throttle, WebRtcPolicy};
use crate::profile::Profile;
use crate::proxy::Proxy;

/// Fluent builder. Every setter returns `self`, so calls chain. `build()`
/// generates a consistent fingerprint from `(os, device, geo, seed)` and applies
/// the overrides you set.
#[derive(Clone, Debug)]
pub struct ProfileBuilder {
    name: String,
    os: Os,
    device: DeviceKind,
    geo: Geo,
    seed: Option<u64>,
    proxy: Option<Proxy>,
    behavior: Behavior,
    network: NetworkPolicy,
    start_url: Option<String>,
    hardened: bool,
}

impl ProfileBuilder {
    /// Start from an OS + device class, with sensible privacy-first defaults.
    pub fn new(os: Os, device: DeviceKind) -> Self {
        Self {
            name: "quark".into(),
            os,
            device,
            geo: Geo::new_york(),
            seed: None,
            proxy: None,
            behavior: Behavior::human(),
            network: NetworkPolicy::default(),
            start_url: None,
            hardened: true,
        }
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Set geography by ISO country code (TR, US, DE, GB). Unknown codes keep the
    /// current geo.
    pub fn country(mut self, code: &str) -> Self {
        if let Some(g) = Geo::by_country(code) {
            self.geo = g;
        }
        self
    }

    /// Set an explicit geography.
    pub fn geo(mut self, geo: Geo) -> Self {
        self.geo = geo;
        self
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    pub fn proxy(mut self, proxy: Proxy) -> Self {
        self.proxy = Some(proxy);
        self
    }

    pub fn behavior(mut self, behavior: Behavior) -> Self {
        self.behavior = behavior;
        self
    }

    /// One-line WebRTC control.
    pub fn webrtc(mut self, policy: WebRtcPolicy) -> Self {
        self.network.webrtc = policy;
        self
    }

    /// Pin the IP stack (avoids the dual-stack IPv4/IPv6 leak).
    pub fn ip_version(mut self, v: IpVersion) -> Self {
        self.network.ip_version = v;
        self
    }

    /// Throttle bandwidth (e.g. [`Throttle::fast_3g`]).
    pub fn throttle(mut self, t: Throttle) -> Self {
        self.network.throttle = Some(t);
        self
    }

    /// Limit requests per domain.
    pub fn rate_limit(mut self, r: RateLimit) -> Self {
        self.network.rate_limit = Some(r);
        self
    }

    /// Block resource types (e.g. `["image", "media", "font"]`) to save bandwidth.
    pub fn block_resources(mut self, kinds: &[&str]) -> Self {
        self.network.block_resource_types = kinds.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn offline(mut self, offline: bool) -> Self {
        self.network.offline = offline;
        self
    }

    pub fn start_url(mut self, url: impl Into<String>) -> Self {
        self.start_url = Some(url.into());
        self
    }

    /// Turn launch hardening on or off (on by default).
    pub fn hardened(mut self, hardened: bool) -> Self {
        self.hardened = hardened;
        self
    }

    /// Build the profile.
    pub fn build(self) -> Profile {
        let seed = self.seed.unwrap_or_else(random_seed);
        let mut p = generate::profile(&self.name, self.os, self.device, self.geo, seed);
        p.proxy = self.proxy;
        p.behavior = self.behavior;
        p.network = self.network;
        p.start_url = self.start_url;
        if !self.hardened {
            p.security = crate::profile::LaunchSecurity {
                isolate_profile: true,
                disable_telemetry: false,
                disable_background_networking: false,
                block_webrtc_leak: false,
                strip_automation_flags: false,
                no_crash_reporter: false,
            };
        }
        p
    }
}

impl Profile {
    /// Start a fluent builder: `Profile::builder(Os::Windows, DeviceKind::Desktop)`.
    pub fn builder(os: Os, device: DeviceKind) -> ProfileBuilder {
        ProfileBuilder::new(os, device)
    }
}

fn random_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consistency;

    #[test]
    fn builder_applies_overrides_and_stays_consistent() {
        let p = ProfileBuilder::new(Os::Windows, DeviceKind::Desktop)
            .name("w1")
            .country("DE")
            .seed(1)
            .webrtc(WebRtcPolicy::DisableAll)
            .ip_version(IpVersion::V4)
            .block_resources(&["image", "font"])
            .start_url("https://example.com")
            .build();

        assert_eq!(p.name, "w1");
        assert_eq!(p.geo.country, "DE");
        assert_eq!(p.network.webrtc, WebRtcPolicy::DisableAll);
        assert_eq!(p.network.ip_version, IpVersion::V4);
        assert_eq!(p.network.block_resource_types, vec!["image", "font"]);
        assert_eq!(p.start_url.as_deref(), Some("https://example.com"));
        assert!(consistency::is_valid(&p));
    }
}
