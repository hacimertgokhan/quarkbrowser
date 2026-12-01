//! Did it *actually* happen? Traffic & playback verification.
//!
//! "We opened the page" is not the same as "the page really loaded". A proxy can
//! swallow a request, a TLS handshake can fail, a video can be blocked by the
//! other side, a blog can return a soft 200 with no body. This module reads the
//! browser's own **Performance** timeline (synchronously, nothing extra
//! injected) to answer concrete questions:
//!
//! - Did the main document complete a **TLS handshake** and return a 2xx?
//! - How many **bytes** actually came down, over which protocol (h2/h3)?
//! - For media: did a `<video>`/`<audio>` **advance its playback clock** — i.e.
//!   did YouTube really start playing — or is it stalled?
//!
//! The Rust side owns the data model and the verdicts; the small JS probes it
//! builds run via `Runtime.evaluate`.

use serde::{Deserialize, Serialize};

/// A verified summary of the main-document load plus its sub-resources, read
/// from `performance.getEntriesByType('navigation'|'resource')`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficTrace {
    pub url: String,
    /// HTTP status of the main document (`PerformanceNavigationTiming.responseStatus`).
    pub status: u16,
    /// Negotiated protocol, e.g. `h2`, `h3`, `http/1.1`.
    pub protocol: String,
    /// Whether the main document completed over TLS.
    pub tls: bool,
    pub dns_ms: f64,
    pub connect_ms: f64,
    /// Time spent in the TLS handshake (ms); `0` means no handshake observed.
    pub tls_ms: f64,
    /// Time to first byte (ms).
    pub ttfb_ms: f64,
    /// Bytes on the wire for the main document (0 when served from cache).
    pub transfer_size: u64,
    pub encoded_size: u64,
    /// Number of sub-resources the page fetched.
    pub resource_count: u32,
    /// Total wire bytes across sub-resources.
    pub resource_bytes: u64,
    /// How many sub-resources used TLS.
    pub tls_resources: u32,
}

impl TrafficTrace {
    /// The JS probe that produces a [`TrafficTrace`]. Returns an object matching
    /// this struct's field names.
    pub const PROBE: &'static str = r#"(() => {
  const nav = performance.getEntriesByType('navigation')[0] || {};
  const res = performance.getEntriesByType('resource');
  let bytes = 0, tls = 0;
  for (const r of res) { bytes += (r.transferSize || 0); if ((r.secureConnectionStart||0) > 0) tls++; }
  const span = (a, b) => (nav[a] && nav[b]) ? Math.max(0, nav[b] - nav[a]) : 0;
  return {
    url: location.href,
    status: nav.responseStatus || 0,
    protocol: nav.nextHopProtocol || '',
    tls: (nav.secureConnectionStart || 0) > 0,
    dnsMs: span('domainLookupStart', 'domainLookupEnd'),
    connectMs: span('connectStart', 'connectEnd'),
    tlsMs: (nav.secureConnectionStart || 0) > 0 ? Math.max(0, nav.connectEnd - nav.secureConnectionStart) : 0,
    ttfbMs: span('requestStart', 'responseStart'),
    transferSize: nav.transferSize || 0,
    encodedSize: nav.encodedBodySize || 0,
    resourceCount: res.length,
    resourceBytes: bytes,
    tlsResources: tls,
  };
})()"#;

    /// A real connection was made: a handshake and/or a negotiated protocol with
    /// a first byte observed.
    pub fn handshake_ok(&self) -> bool {
        (self.tls || !self.protocol.is_empty()) && (self.ttfb_ms > 0.0 || self.transfer_size > 0)
    }

    /// Real bytes actually came down (document or sub-resources).
    pub fn got_bytes(&self) -> bool {
        self.transfer_size > 0 || self.resource_bytes > 0 || self.encoded_size > 0
    }

    /// The main document returned a usable status (2xx/3xx), or the browser
    /// could not expose a status (cross-origin opaque) but bytes arrived.
    pub fn status_ok(&self) -> bool {
        matches!(self.status, 200..=399) || (self.status == 0 && self.got_bytes())
    }

    /// Overall verdict: the navigation genuinely completed with real traffic.
    pub fn verified(&self) -> bool {
        self.handshake_ok() && self.got_bytes() && self.status_ok()
    }
}

/// The result of watching a media element's playback clock over a window.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackProbe {
    /// Whether the selector matched an element.
    pub found: bool,
    /// Seconds the playback clock advanced during the sample window.
    pub advanced: f64,
    pub from: f64,
    pub to: f64,
    /// `HTMLMediaElement.readyState` at the end (4 = HAVE_ENOUGH_DATA).
    pub ready_state: u8,
    pub paused: bool,
    pub duration: f64,
    /// Far edge of the last `played` range (seconds).
    pub played_end: f64,
    /// Decoded video width (0 for audio or if not yet decoded).
    pub video_width: u32,
}

impl PlaybackProbe {
    /// Build the JS probe for `selector`, sampling over `window_ms`. The returned
    /// expression is a promise `Runtime.evaluate` resolves (awaitPromise).
    pub fn probe_js(selector: &str, window_ms: u32) -> String {
        // Embed the selector as a JSON string literal so quotes are safe.
        let sel = serde_json::to_string(selector).unwrap_or_else(|_| "\"video\"".into());
        format!(
            r#"(async () => {{
  const el = document.querySelector({sel});
  if (!el) return {{ found: false }};
  const t0 = el.currentTime;
  try {{ await el.play(); }} catch (e) {{}}
  await new Promise((r) => setTimeout(r, {window_ms}));
  const played = (el.played && el.played.length) ? el.played.end(el.played.length - 1) : 0;
  return {{
    found: true,
    from: t0,
    to: el.currentTime,
    advanced: Math.max(0, el.currentTime - t0),
    readyState: el.readyState,
    paused: el.paused,
    duration: isFinite(el.duration) ? el.duration : 0,
    playedEnd: played,
    videoWidth: el.videoWidth || 0,
  }};
}})()"#
        )
    }

    /// The element exists and its clock advanced — it is genuinely playing.
    pub fn is_playing(&self) -> bool {
        self.found && self.advanced > 0.05 && !self.paused
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn trace(v: serde_json::Value) -> TrafficTrace {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn verified_when_tls_bytes_and_status_ok() {
        let t = trace(json!({
            "url": "https://x", "status": 200, "protocol": "h2", "tls": true,
            "dnsMs": 3.0, "connectMs": 20.0, "tlsMs": 12.0, "ttfbMs": 40.0,
            "transferSize": 14000, "encodedSize": 42000,
            "resourceCount": 12, "resourceBytes": 230000, "tlsResources": 12
        }));
        assert!(t.handshake_ok());
        assert!(t.got_bytes());
        assert!(t.status_ok());
        assert!(t.verified());
    }

    #[test]
    fn not_verified_when_nothing_arrived() {
        let t = trace(json!({
            "url": "https://x", "status": 0, "protocol": "", "tls": false,
            "dnsMs": 0.0, "connectMs": 0.0, "tlsMs": 0.0, "ttfbMs": 0.0,
            "transferSize": 0, "encodedSize": 0,
            "resourceCount": 0, "resourceBytes": 0, "tlsResources": 0
        }));
        assert!(!t.handshake_ok());
        assert!(!t.got_bytes());
        assert!(!t.verified());
    }

    #[test]
    fn opaque_cross_origin_with_bytes_counts() {
        // status unavailable (0) but bytes came down and a protocol negotiated.
        let t = trace(json!({
            "url": "https://x", "status": 0, "protocol": "h3", "tls": true,
            "dnsMs": 1.0, "connectMs": 10.0, "tlsMs": 5.0, "ttfbMs": 25.0,
            "transferSize": 9000, "encodedSize": 20000,
            "resourceCount": 3, "resourceBytes": 50000, "tlsResources": 3
        }));
        assert!(t.status_ok());
        assert!(t.verified());
    }

    #[test]
    fn playback_probe_embeds_selector_safely() {
        let js = PlaybackProbe::probe_js("video.main[data-x=\"y\"]", 1500);
        assert!(js.contains("1500"));
        assert!(js.contains("querySelector("));
        // The selector's quotes must be escaped into a JSON string.
        assert!(js.contains("data-x=\\\"y\\\""));
    }

    #[test]
    fn is_playing_requires_advance() {
        let mut p = PlaybackProbe {
            found: true,
            advanced: 1.2,
            paused: false,
            ..Default::default()
        };
        assert!(p.is_playing());
        p.advanced = 0.0;
        assert!(!p.is_playing());
        p.advanced = 1.2;
        p.paused = true;
        assert!(!p.is_playing());
    }
}
