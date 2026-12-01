//! Profile: a Quark instance's entire identity in one disk-writable unit.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::behavior::Behavior;
use crate::error::Result;
use crate::fingerprint::Fingerprint;
use crate::geo::Geo;
use crate::network::NetworkPolicy;
use crate::proxy::Proxy;

/// Security / hardening switches applied at browser launch.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSecurity {
    /// Use an isolated, ephemeral user-data directory per session.
    pub isolate_profile: bool,
    /// Disable telemetry / metrics / default-browser checks.
    pub disable_telemetry: bool,
    /// Cut background network traffic (component updates, preconnect, etc.).
    pub disable_background_networking: bool,
    /// Block WebRTC local-IP leaks at launch.
    pub block_webrtc_leak: bool,
    /// Remove automation signals (AutomationControlled, enable-automation).
    pub strip_automation_flags: bool,
    /// Disable the crash reporter.
    pub no_crash_reporter: bool,
}

impl Default for LaunchSecurity {
    fn default() -> Self {
        Self {
            isolate_profile: true,
            disable_telemetry: true,
            disable_background_networking: true,
            block_webrtc_leak: true,
            strip_automation_flags: true,
            no_crash_reporter: true,
        }
    }
}

/// A Quark instance's full identity. Shareable as JSON and written to disk.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Human-readable name, e.g. "tr-desktop-01".
    pub name: String,
    /// The seed used to reproduce this profile (0 = unknown / hand-edited).
    #[serde(default)]
    pub seed: u64,
    pub fingerprint: Fingerprint,
    pub geo: Geo,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<Proxy>,
    #[serde(default)]
    pub behavior: Behavior,
    #[serde(default)]
    pub network: NetworkPolicy,
    #[serde(default)]
    pub media: crate::media::MediaPolicy,
    #[serde(default)]
    pub security: LaunchSecurity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_url: Option<String>,
}

impl Profile {
    /// Serialize to JSON (readable, indented).
    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Parse from JSON.
    pub fn from_json(s: &str) -> Result<Self> {
        Ok(serde_json::from_str(s)?)
    }

    /// Write to a file.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        std::fs::write(path, self.to_json()?)?;
        Ok(())
    }

    /// Read from a file.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let s = std::fs::read_to_string(path)?;
        Self::from_json(&s)
    }

    /// Does this profile's geography conflict with the proxy's expected geography?
    /// (A shortcut for the timezone/IP consistency check.)
    pub fn geo_conflicts_with_proxy(&self) -> bool {
        match self.proxy.as_ref().and_then(|p| p.expected_geo.as_ref()) {
            Some(expected) => {
                expected.timezone != self.geo.timezone
                    || !expected.country.eq_ignore_ascii_case(&self.geo.country)
            }
            None => false,
        }
    }
}
