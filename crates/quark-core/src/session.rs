//! Durable sessions: a cookie jar that keeps you logged in across restarts.
//!
//! The single biggest reason an anti-detect browser "falls out" of a session
//! (Google signs you out, a site asks you to log in again) is that the cookies
//! were never persisted, or were persisted while *losing an attribute* the site
//! relies on. A `__Secure-` cookie dropped back without `Secure`, a `__Host-`
//! cookie that gains a `Domain`, a rotating refresh cookie
//! (`__Secure-1PSIDTS`) that is saved once and never refreshed — any of these
//! invalidates the login.
//!
//! This module models a cookie with **every** attribute Chromium exposes over
//! CDP, round-trips it losslessly to JSON, and understands which cookies are the
//! high-value session anchors (so we can report whether a jar still holds a live
//! login). It is pure data — no browser, no I/O beyond reading/writing a file —
//! so it is testable and shared by both tiers.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::Result;
use crate::profile::Profile;

/// A stable fingerprint of the *device-identity* fields a site (notably Google)
/// uses to decide "is this the same machine I saw before?". Two launches that
/// produce the same digest look like **one device**; a changed digest is what
/// makes Google treat you as a new device and challenge or sign you out.
///
/// It deliberately covers only the durable, cross-session surface — user-agent,
/// platform, CPU/RAM, screen geometry + DPR, GPU strings, timezone and locale —
/// not per-request noise. Being a pure function of the profile, the *same seed*
/// always yields the *same device*.
pub fn device_digest(profile: &Profile) -> String {
    let fp = &profile.fingerprint;
    let n = &fp.navigator;
    let s = &fp.screen;
    let g = &fp.webgl;
    let canonical = format!(
        "{}|{}|{}|{}|{}|{}x{}@{}|{}|{}|{}|{}",
        n.user_agent,
        n.platform,
        n.vendor,
        n.hardware_concurrency,
        n.device_memory,
        s.width,
        s.height,
        s.device_pixel_ratio,
        g.vendor,
        g.renderer,
        profile.geo.timezone,
        profile.geo.locale,
    );
    format!("{:016x}", fnv1a64(canonical.as_bytes()))
}

/// FNV-1a 64-bit — small, dependency-free, stable across platforms and runs.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// `SameSite` policy, spelled exactly as CDP/Chromium expect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SameSite {
    Strict,
    Lax,
    None,
}

impl SameSite {
    fn as_cdp(&self) -> &'static str {
        match self {
            SameSite::Strict => "Strict",
            SameSite::Lax => "Lax",
            SameSite::None => "None",
        }
    }
    fn from_cdp(s: &str) -> Option<Self> {
        match s {
            "Strict" => Some(SameSite::Strict),
            "Lax" => Some(SameSite::Lax),
            "None" => Some(SameSite::None),
            _ => None,
        }
    }
}

/// One cookie with the full attribute set Chromium reports over CDP.
///
/// Field names serialise to the CDP `Network.Cookie` shape so a jar is also a
/// human-readable record of exactly what a site set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    #[serde(default = "default_path")]
    pub path: String,
    /// Expiry as a UNIX timestamp in seconds; `None` for a session cookie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<f64>,
    #[serde(default)]
    pub http_only: bool,
    #[serde(default)]
    pub secure: bool,
    /// True when this is a session cookie (no persistent expiry).
    #[serde(default)]
    pub session: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_site: Option<SameSite>,
    /// CHIPS partition key (partitioned cookies); preserved verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition_key: Option<Value>,
    /// Source scheme (`Secure` / `NonSecure` / `Unset`) — kept for fidelity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_scheme: Option<String>,
}

fn default_path() -> String {
    "/".to_string()
}

impl Cookie {
    /// Parse one CDP `Network.Cookie` object.
    pub fn from_cdp(v: &Value) -> Option<Cookie> {
        let name = v.get("name")?.as_str()?.to_string();
        let domain = v.get("domain")?.as_str()?.to_string();
        let expires = v.get("expires").and_then(Value::as_f64).filter(|e| *e > 0.0);
        Some(Cookie {
            name,
            value: v.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
            domain,
            path: v
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("/")
                .to_string(),
            expires,
            http_only: v.get("httpOnly").and_then(Value::as_bool).unwrap_or(false),
            secure: v.get("secure").and_then(Value::as_bool).unwrap_or(false),
            session: v.get("session").and_then(Value::as_bool).unwrap_or(expires.is_none()),
            same_site: v
                .get("sameSite")
                .and_then(Value::as_str)
                .and_then(SameSite::from_cdp),
            partition_key: v.get("partitionKey").cloned(),
            source_scheme: v
                .get("sourceScheme")
                .and_then(Value::as_str)
                .map(str::to_string),
        })
    }

    /// Render as a `Network.CookieParam` for `Network.setCookies`, preserving
    /// every attribute the site depends on (prefix rules included).
    pub fn to_cdp_param(&self) -> Value {
        let mut o = serde_json::Map::new();
        o.insert("name".into(), json!(self.name));
        o.insert("value".into(), json!(self.value));
        o.insert("domain".into(), json!(self.domain));
        o.insert("path".into(), json!(self.path));
        // `__Secure-`/`__Host-` prefixed cookies are rejected by Chromium unless
        // Secure is set; enforce it so a round-trip never silently drops them.
        let secure = self.secure || self.requires_secure();
        o.insert("secure".into(), json!(secure));
        o.insert("httpOnly".into(), json!(self.http_only));
        if let Some(ss) = self.same_site {
            o.insert("sameSite".into(), json!(ss.as_cdp()));
        }
        if let Some(e) = self.expires {
            o.insert("expires".into(), json!(e));
        }
        if let Some(pk) = &self.partition_key {
            o.insert("partitionKey".into(), pk.clone());
        }
        if let Some(scheme) = &self.source_scheme {
            o.insert("sourceScheme".into(), json!(scheme));
        }
        Value::Object(o)
    }

    /// Prefixed cookies (`__Secure-`, `__Host-`) are only valid when Secure.
    pub fn requires_secure(&self) -> bool {
        self.name.starts_with("__Secure-") || self.name.starts_with("__Host-")
    }

    /// Is this cookie expired relative to `now` (UNIX seconds)? Session cookies
    /// never "expire" by timestamp.
    pub fn is_expired(&self, now: f64) -> bool {
        matches!(self.expires, Some(e) if e <= now)
    }

    /// A stable identity: a cookie is (name, domain, path).
    fn key(&self) -> (String, String, String) {
        (self.name.clone(), self.domain.clone(), self.path.clone())
    }
}

/// Cookie names that anchor a login and must survive a restart intact. These are
/// the ones whose loss logs you out; the `*TS` variants additionally **rotate**,
/// so they must be re-saved every session, not just written once.
pub const GOOGLE_AUTH_COOKIES: &[&str] = &[
    // Legacy cross-service auth.
    "SID", "HSID", "SSID", "APISID", "SAPISID", "SIDCC",
    // accounts.google.com.
    "LSID", "LSOSID", "ACCOUNT_CHOOSER",
    // First/third-party partitioned auth (current).
    "__Secure-1PSID", "__Secure-3PSID",
    "__Secure-1PAPISID", "__Secure-3PAPISID",
    "__Secure-1PSIDCC", "__Secure-3PSIDCC",
    // Rotating refresh tokens — stale copies get you signed out.
    "__Secure-1PSIDTS", "__Secure-3PSIDTS",
];

/// A collection of cookies with lossless persistence and session awareness.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CookieJar {
    /// The device-identity digest this session was captured under, if any.
    /// Restoring a jar under a *different* device identity is what makes Google
    /// see a second device — [`CookieJar::device_matches`] flags exactly that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// When the jar was last saved (UNIX seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_at: Option<f64>,
    #[serde(default)]
    pub cookies: Vec<Cookie>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }

    /// Build a jar from a CDP `getAllCookies` / `getCookies` result (the array
    /// under `cookies`, or a bare array).
    pub fn from_cdp(value: &Value) -> Self {
        let arr = value
            .get("cookies")
            .and_then(Value::as_array)
            .or_else(|| value.as_array());
        let cookies = arr
            .map(|a| a.iter().filter_map(Cookie::from_cdp).collect())
            .unwrap_or_default();
        Self {
            cookies,
            ..Default::default()
        }
    }

    /// The `cookies` array for `Network.setCookies`.
    pub fn to_cdp_params(&self) -> Value {
        Value::Array(self.cookies.iter().map(Cookie::to_cdp_param).collect())
    }

    /// Merge another jar in, newer cookies (by name+domain+path) winning.
    pub fn merge(&mut self, other: &CookieJar) {
        for c in &other.cookies {
            if let Some(slot) = self.cookies.iter_mut().find(|e| e.key() == c.key()) {
                *slot = c.clone();
            } else {
                self.cookies.push(c.clone());
            }
        }
    }

    /// Drop cookies that have passed their expiry. Returns how many were removed.
    pub fn prune_expired(&mut self, now: f64) -> usize {
        let before = self.cookies.len();
        self.cookies.retain(|c| !c.is_expired(now));
        before - self.cookies.len()
    }

    /// Only the cookies for a given registrable-ish domain suffix (`google.com`).
    pub fn for_domain<'a>(&'a self, suffix: &'a str) -> impl Iterator<Item = &'a Cookie> {
        self.cookies.iter().filter(move |c| {
            let d = c.domain.trim_start_matches('.');
            d == suffix || d.ends_with(&format!(".{suffix}"))
        })
    }

    /// The Google login-anchor cookies present in this jar.
    pub fn google_auth(&self) -> Vec<&Cookie> {
        let names: BTreeSet<&str> = GOOGLE_AUTH_COOKIES.iter().copied().collect();
        self.for_domain("google.com")
            .filter(|c| names.contains(c.name.as_str()))
            .collect()
    }

    /// Heuristic: does this jar still carry a usable Google login? A live login
    /// needs a primary SID anchor **and** its rotating refresh token.
    pub fn holds_google_login(&self) -> bool {
        let present: BTreeSet<&str> =
            self.google_auth().iter().map(|c| c.name.as_str()).collect();
        let has_anchor = present.contains("SID") || present.contains("__Secure-1PSID");
        let has_refresh =
            present.contains("__Secure-1PSIDTS") || present.contains("__Secure-3PSIDTS");
        has_anchor && has_refresh
    }

    /// Stamp this jar with a device-identity digest (see [`device_digest`]).
    pub fn stamp_device(&mut self, digest: impl Into<String>) {
        self.device = Some(digest.into());
    }

    /// Compare the jar's stored device digest with `current`:
    /// - `Some(true)`  — same device identity, safe to reuse.
    /// - `Some(false)` — captured under a *different* identity; reusing it risks
    ///   Google seeing two devices (challenge / sign-out).
    /// - `None`        — the jar carries no stamp, so nothing to compare.
    pub fn device_matches(&self, current: &str) -> Option<bool> {
        self.device.as_deref().map(|d| d == current)
    }

    /// Save to a pretty JSON file.
    pub fn save(&self, path: &Path) -> Result<()> {
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(path, text)?;
        Ok(())
    }

    /// Load from a JSON file written by [`CookieJar::save`].
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cdp(name: &str, domain: &str, secure: bool, expires: Option<f64>) -> Value {
        json!({
            "name": name, "value": "v", "domain": domain, "path": "/",
            "secure": secure, "httpOnly": true,
            "sameSite": "None", "session": expires.is_none(),
            "expires": expires.unwrap_or(-1.0),
        })
    }

    #[test]
    fn roundtrip_preserves_secure_prefix() {
        // A __Secure- cookie saved without `secure` must still come back secure.
        let c = Cookie::from_cdp(&cdp("__Secure-1PSID", ".google.com", false, Some(2e9))).unwrap();
        assert!(c.requires_secure());
        let param = c.to_cdp_param();
        assert_eq!(param["secure"], json!(true), "prefix cookie forced Secure");
        assert_eq!(param["name"], json!("__Secure-1PSID"));
    }

    #[test]
    fn detects_live_google_login() {
        let value = json!({ "cookies": [
            cdp("SID", ".google.com", false, Some(2e9)),
            cdp("__Secure-1PSID", ".google.com", true, Some(2e9)),
            cdp("__Secure-1PSIDTS", ".google.com", true, Some(2e9)),
            cdp("NID", ".google.com", false, Some(2e9)),
        ]});
        let jar = CookieJar::from_cdp(&value);
        assert_eq!(jar.google_auth().len(), 3, "SID + 1PSID + 1PSIDTS");
        assert!(jar.holds_google_login());
    }

    #[test]
    fn missing_refresh_token_is_not_a_live_login() {
        let value = json!({ "cookies": [ cdp("SID", ".google.com", false, Some(2e9)) ]});
        let jar = CookieJar::from_cdp(&value);
        assert!(!jar.holds_google_login(), "no *SIDTS refresh => stale");
    }

    #[test]
    fn prune_drops_only_expired() {
        let value = json!({ "cookies": [
            cdp("old", ".x.com", false, Some(100.0)),
            cdp("fresh", ".x.com", false, Some(2e9)),
            cdp("sess", ".x.com", false, None),
        ]});
        let mut jar = CookieJar::from_cdp(&value);
        assert_eq!(jar.prune_expired(1000.0), 1);
        assert_eq!(jar.len(), 2);
    }

    #[test]
    fn merge_newer_wins_and_adds() {
        let mut a = CookieJar::from_cdp(&json!({ "cookies": [cdp("x", ".a.com", false, Some(2e9))]}));
        let mut updated = Cookie::from_cdp(&cdp("x", ".a.com", false, Some(2e9))).unwrap();
        updated.value = "new".into();
        let b = CookieJar {
            cookies: vec![updated, Cookie::from_cdp(&cdp("y", ".a.com", false, Some(2e9))).unwrap()],
            ..Default::default()
        };
        a.merge(&b);
        assert_eq!(a.len(), 2);
        assert_eq!(a.cookies.iter().find(|c| c.name == "x").unwrap().value, "new");
    }

    #[test]
    fn device_digest_is_stable_and_identity_sensitive() {
        use crate::device::{DeviceKind, Os};
        use crate::generate;
        use crate::geo::Geo;
        // Same seed + identity => same device (Google sees one machine).
        let a = generate::profile("p", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 7);
        let b = generate::profile("p", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 7);
        assert_eq!(device_digest(&a), device_digest(&b));
        // A different OS identity => a different device.
        let c = generate::profile("p", Os::MacOs, DeviceKind::Desktop, Geo::frankfurt(), 7);
        assert_ne!(device_digest(&a), device_digest(&c));
    }

    #[test]
    fn device_match_flags_mismatch() {
        let mut jar = CookieJar::new();
        assert_eq!(jar.device_matches("abc"), None);
        jar.stamp_device("abc");
        assert_eq!(jar.device_matches("abc"), Some(true));
        assert_eq!(jar.device_matches("xyz"), Some(false));
    }

    #[test]
    fn for_domain_matches_suffix_not_substring() {
        let jar = CookieJar::from_cdp(&json!({ "cookies": [
            cdp("a", ".google.com", false, Some(2e9)),
            cdp("b", "mail.google.com", false, Some(2e9)),
            cdp("c", "notgoogle.com", false, Some(2e9)),
            cdp("d", "evil-google.com.attacker.net", false, Some(2e9)),
        ]}));
        let names: Vec<_> = jar.for_domain("google.com").map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["a", "b"]);
    }
}
