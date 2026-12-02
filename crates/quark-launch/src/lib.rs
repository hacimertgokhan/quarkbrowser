//! Launches a Chromium-family browser as a hardened, de-Googled Quark instance
//! and applies a [`Profile`]'s identity over CDP.
//!
//! Two layers of defence:
//!
//! 1. **Launch flags** — strip automation signals, silence Google's background
//!    integrations (variations/UMA/Safe-Browsing reporting/translate/optimization
//!    guide/domain reliability/…), block WebRTC local-IP leaks, set the UA,
//!    language, window size and proxy *before* the first byte of navigation.
//! 2. **CDP overrides** — user-agent + Client-Hints metadata, device metrics,
//!    timezone, locale, geolocation, touch emulation, network throttling, and the
//!    stealth script injected on every new document.
//!
//! This is Tier 1. It is effective against common and mid-tier detectors; the
//! engine-level Tier 0 patches (see `patches/`) are what make the same values
//! indistinguishable from a stock build.

#![forbid(unsafe_code)]
// LaunchError wraps CdpError (which embeds tungstenite::Error); see quark-cdp.
#![allow(clippy::result_large_err)]

pub mod fetch;

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use quark_cdp::CdpClient;
use quark_core::network::WebRtcPolicy;
use quark_core::trace::{PlaybackProbe, TrafficTrace};
use quark_core::{spoof, CookieJar, Profile};
use serde_json::{json, Value};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LaunchError {
    #[error(
        "no Chromium-family browser found; set executable explicitly or install Chrome/Chromium"
    )]
    BrowserNotFound,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("CDP error: {0}")]
    Cdp(#[from] quark_cdp::CdpError),
    #[error("core error: {0}")]
    Core(#[from] quark_core::Error),
    #[error("timed out waiting for the DevTools endpoint on port {0}")]
    CdpTimeout(u16),
    #[error("browser download failed: {0}")]
    Fetch(String),
    #[error("the browser failed to start:\n{0}")]
    BrowserStartup(String),
}

pub type Result<T> = std::result::Result<T, LaunchError>;

/// Options independent of the profile.
#[derive(Clone, Debug, Default)]
pub struct LaunchOptions {
    /// Explicit browser binary; otherwise auto-detected.
    pub executable: Option<PathBuf>,
    /// Run without a visible window. (Screen automation needs a visible window.)
    pub headless: bool,
    /// Visible, interactive window: let the real window drive the viewport
    /// (skip fixed device-metrics emulation and maximize on launch) so resizing
    /// and fullscreen behave normally. Ignored for mobile profiles, which keep
    /// their emulated viewport.
    pub responsive: bool,
    /// Remote debugging port; 0 = pick a free one.
    pub port: u16,
    /// Keep the user-data directory after the browser exits.
    pub keep_user_data: bool,
    /// Explicit user-data directory; otherwise a fresh temporary one.
    pub user_data_dir: Option<PathBuf>,
    /// Extra raw browser flags appended before the start URL (e.g.
    /// `--no-sandbox` in a container, or `--disable-gpu` on a headless CI box).
    pub extra_args: Vec<String>,
    /// When no browser is found, download Chrome-for-Testing into a per-user
    /// cache and use it. Progress is printed to stderr. Off by default so a
    /// library never triggers a large download unexpectedly; the CLI turns it on.
    pub auto_download: bool,
}

impl LaunchOptions {
    /// Options for a **durable** profile: a stable on-disk user-data directory
    /// (keyed by `name`) that is kept between runs, so cookies, local storage
    /// and logins survive a restart. This is the base for "don't sign me out".
    pub fn persistent(name: &str) -> Self {
        Self {
            keep_user_data: true,
            user_data_dir: Some(persistent_user_data_dir(name)),
            ..Self::default()
        }
    }
}

/// The public IP addresses a running browser actually exits from.
#[derive(Clone, Debug, Default)]
pub struct IpReport {
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
}

impl IpReport {
    /// True when both stacks resolved to an address — the dual-stack situation
    /// where IPv4-only and IPv6-capable sites can see two different exits.
    pub fn is_dual_stack(&self) -> bool {
        self.ipv4.is_some() && self.ipv6.is_some()
    }
}

/// A running Quark instance plus its control channel.
pub struct LaunchedBrowser {
    pub pid: u32,
    pub port: u16,
    pub ws_endpoint: String,
    pub user_data_dir: PathBuf,
    pub warnings: Vec<String>,
    /// The device-identity digest this instance presents (see
    /// [`quark_core::session::device_digest`]). Stable for a given profile seed,
    /// so the same seed is seen as the same device across restarts.
    pub device_digest: String,
    page_session: String,
    keep_user_data: bool,
    responsive: bool,
    child: Child,
    cdp: CdpClient,
}

impl LaunchedBrowser {
    /// Launch the browser for `profile` and apply all overrides.
    pub fn launch(profile: &Profile, opts: &LaunchOptions) -> Result<Self> {
        // Resolve the browser and whether it is a Quark-managed download.
        let (exe, managed) = match &opts.executable {
            Some(p) => (p.clone(), false),
            None => match find_browser() {
                Some(p) => (p, false),
                None => match fetch::cached() {
                    Some(p) => (p, true),
                    None if opts.auto_download => {
                        (fetch::download(|m| eprintln!("quark: {m}"))?, true)
                    }
                    None => return Err(LaunchError::BrowserNotFound),
                },
            },
        };

        let user_data_dir = match &opts.user_data_dir {
            Some(p) => p.clone(),
            None => fresh_user_data_dir(&profile.name)?,
        };
        std::fs::create_dir_all(&user_data_dir)?;

        let port = if opts.port != 0 {
            opts.port
        } else {
            free_port()?
        };
        // Launch to about:blank and navigate to the real start URL only after
        // the stealth init-script is registered — otherwise the *first* page
        // loads before the spoof is in place and sees the raw browser.
        let deferred_start = profile
            .start_url
            .clone()
            .filter(|u| u != "about:blank" && !u.is_empty());
        let mut launch_profile = profile.clone();
        launch_profile.start_url = None;

        // A Quark-downloaded Chrome-for-Testing has no SUID sandbox helper, and
        // modern Linux (Ubuntu 23.10+/24.04) blocks the unprivileged-userns
        // sandbox — so it must run with --no-sandbox or it dies before the
        // DevTools endpoint comes up. Also harden against a tiny /dev/shm.
        let mut eff_opts = opts.clone();
        if managed && cfg!(target_os = "linux") {
            // --no-sandbox is required (see above); --test-type suppresses the
            // yellow "unsupported command-line flag: --no-sandbox" warning bar it
            // would otherwise show, and --disable-infobars hides the rest.
            for flag in [
                "--no-sandbox",
                "--disable-dev-shm-usage",
                "--test-type",
                "--disable-infobars",
            ] {
                if !eff_opts.extra_args.iter().any(|a| a == flag) {
                    eff_opts.extra_args.push(flag.to_string());
                }
            }
        }
        let args = build_args(&launch_profile, &eff_opts, &user_data_dir, port);

        // Capture the browser's stderr so a startup failure (missing shared
        // library, blocked sandbox, …) is reported instead of a bare timeout.
        let log_path = user_data_dir.join("quark-browser-stderr.log");
        let stderr = std::fs::File::create(&log_path)
            .map(Stdio::from)
            .unwrap_or_else(|_| Stdio::null());

        // Write the profile next to the browser and expose it via QUARK_PROFILE.
        // A Tier 0 (patched) engine reads this to source its fingerprint from
        // inside the browser; a stock Chromium ignores the unknown env var, so
        // this is harmless either way and unifies the two tiers.
        let profile_path = user_data_dir.join("quark-profile.json");
        let _ = profile.to_json().map(|j| std::fs::write(&profile_path, j));

        let mut child = Command::new(&exe)
            .args(&args)
            .env("QUARK_PROFILE", &profile_path)
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()?;
        let pid = child.id();

        // Connect to the DevTools endpoint. If the requested port never answers
        // (e.g. Chrome picked a different one, or the box is slow), fall back to
        // the port Chrome actually wrote to DevToolsActivePort.
        let (ws_endpoint, mut cdp, port) =
            match connect_cdp("127.0.0.1", port, Duration::from_secs(30)) {
                Ok((ws, cdp)) => (ws, cdp, port),
                Err(first) => match read_devtools_port(&user_data_dir).filter(|p| *p != port) {
                    Some(actual) => {
                        let (ws, cdp) = connect_cdp("127.0.0.1", actual, Duration::from_secs(10))?;
                        (ws, cdp, actual)
                    }
                    None => {
                        // Surface the browser's own error, and whether it exited.
                        let _ = child.kill();
                        let hint = browser_failure_hint(&log_path, child.try_wait().ok().flatten());
                        return Err(match hint {
                            Some(h) => LaunchError::BrowserStartup(h),
                            None => first,
                        });
                    }
                },
            };
        let page_session = cdp.attach_first_page()?;

        let mut browser = Self {
            pid,
            port,
            ws_endpoint,
            user_data_dir,
            warnings: Vec::new(),
            device_digest: quark_core::session::device_digest(profile),
            page_session,
            keep_user_data: opts.keep_user_data,
            responsive: opts.responsive,
            child,
            cdp,
        };
        browser.apply_overrides(profile)?;
        // Now the spoof is registered for every new document: load the target.
        if let Some(url) = deferred_start {
            browser.navigate(&url)?;
        }
        Ok(browser)
    }

    // ----- runtime controls (easy knobs for automation) -------------------

    /// Navigate the page to a URL.
    pub fn navigate(&mut self, url: &str) -> Result<()> {
        let s = self.page_session.clone();
        self.cdp
            .send("Page.navigate", json!({ "url": url }), Some(&s))?;
        Ok(())
    }

    /// Evaluate an expression in the page and return its value (awaits promises).
    pub fn evaluate(&mut self, expression: &str) -> Result<Value> {
        let s = self.page_session.clone();
        let res = self.cdp.send(
            "Runtime.evaluate",
            json!({ "expression": expression, "returnByValue": true, "awaitPromise": true }),
            Some(&s),
        )?;
        Ok(res.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    /// Toggle offline mode.
    pub fn set_offline(&mut self, offline: bool) -> Result<()> {
        let s = self.page_session.clone();
        self.cdp.send(
            "Network.emulateNetworkConditions",
            json!({ "offline": offline, "latency": 0, "downloadThroughput": -1, "uploadThroughput": -1 }),
            Some(&s),
        )?;
        Ok(())
    }

    /// Block URLs matching the given patterns (e.g. `["*://*/*.png"]`).
    pub fn block_urls(&mut self, patterns: &[String]) -> Result<()> {
        let s = self.page_session.clone();
        self.cdp.send(
            "Network.setBlockedURLs",
            json!({ "urls": patterns }),
            Some(&s),
        )?;
        Ok(())
    }

    /// Override geolocation live.
    pub fn set_geolocation(&mut self, geo: &quark_core::Geo) -> Result<()> {
        let s = self.page_session.clone();
        self.cdp.send(
            "Emulation.setGeolocationOverride",
            json!({ "latitude": geo.latitude, "longitude": geo.longitude, "accuracy": geo.accuracy }),
            Some(&s),
        )?;
        Ok(())
    }

    /// Get all cookies (browser-wide).
    pub fn get_cookies(&mut self) -> Result<Value> {
        let s = self.page_session.clone();
        let r = self
            .cdp
            .send("Network.getAllCookies", json!({}), Some(&s))?;
        Ok(r.get("cookies").cloned().unwrap_or(Value::Array(vec![])))
    }

    /// Set cookies (CDP `Network.Cookie` array).
    pub fn set_cookies(&mut self, cookies: Value) -> Result<()> {
        let s = self.page_session.clone();
        self.cdp.send(
            "Network.setCookies",
            json!({ "cookies": cookies }),
            Some(&s),
        )?;
        Ok(())
    }

    /// Clear all cookies.
    pub fn clear_cookies(&mut self) -> Result<()> {
        let s = self.page_session.clone();
        self.cdp
            .send("Network.clearBrowserCookies", json!({}), Some(&s))?;
        Ok(())
    }

    // ----- durable sessions (stay logged in across restarts) --------------

    /// Export every live cookie as a lossless [`CookieJar`] — including the
    /// Secure/HttpOnly/SameSite/`__Secure-` prefix/CHIPS attributes a site
    /// relies on to accept the cookie back.
    pub fn export_cookies(&mut self) -> Result<CookieJar> {
        Ok(CookieJar::from_cdp(&self.get_cookies()?))
    }

    /// Install a [`CookieJar`] into the running browser, re-applying every
    /// attribute exactly. Expired cookies are skipped.
    pub fn import_cookies(&mut self, jar: &CookieJar) -> Result<usize> {
        let now = unix_now();
        let mut live = jar.clone();
        live.prune_expired(now);
        if live.is_empty() {
            return Ok(0);
        }
        let count = live.len();
        self.set_cookies(live.to_cdp_params())?;
        Ok(count)
    }

    /// Persist the current session's cookies to `path`, merging over anything
    /// already stored there (so rotating refresh tokens like `__Secure-1PSIDTS`
    /// are kept fresh). The jar is stamped with this instance's device identity.
    /// Returns the number of cookies now stored.
    pub fn save_session(&mut self, path: &Path) -> Result<usize> {
        let fresh = self.export_cookies()?;
        let mut jar = CookieJar::load(path).unwrap_or_default();
        jar.merge(&fresh);
        jar.prune_expired(unix_now());
        jar.stamp_device(self.device_digest.clone());
        jar.saved_at = Some(unix_now());
        jar.save(path)?;
        Ok(jar.len())
    }

    /// Load cookies from `path` into the running browser (if the file exists).
    /// Call this right after launch, before navigating to the logged-in site.
    ///
    /// If the jar was captured under a *different* device identity, a warning is
    /// recorded (reusing it risks the site seeing a second device) but the
    /// cookies are still applied.
    pub fn load_session(&mut self, path: &Path) -> Result<usize> {
        if !path.exists() {
            return Ok(0);
        }
        let jar = CookieJar::load(path)?;
        if jar.device_matches(&self.device_digest) == Some(false) {
            self.warnings.push(
                "session was captured under a different device identity; \
                 reusing it may make the site see a new device (use the same profile seed)"
                    .to_string(),
            );
        }
        self.import_cookies(&jar)
    }

    /// Whether a saved jar's device identity matches this instance (see
    /// [`CookieJar::device_matches`]).
    pub fn session_device_matches(&self, jar: &CookieJar) -> Option<bool> {
        jar.device_matches(&self.device_digest)
    }

    // ----- traffic & playback verification --------------------------------

    /// Read the browser's Performance timeline for the current page: TLS
    /// handshake, status, protocol, bytes and sub-resource totals. Proves the
    /// navigation produced *real* traffic rather than a silent failure.
    pub fn traffic_trace(&mut self) -> Result<TrafficTrace> {
        let v = self.evaluate(TrafficTrace::PROBE)?;
        Ok(serde_json::from_value(v).unwrap_or_default())
    }

    /// Watch a media element (`selector`, e.g. `"video"`) for `window_ms` and
    /// report whether its playback clock advanced — i.e. whether the video/audio
    /// is genuinely playing (the far side accepted and is streaming), not stalled.
    pub fn probe_playback(&mut self, selector: &str, window_ms: u32) -> Result<PlaybackProbe> {
        let js = PlaybackProbe::probe_js(selector, window_ms);
        let v = self.evaluate(&js)?;
        Ok(serde_json::from_value(v).unwrap_or_default())
    }

    /// Capture a PNG screenshot of the current page, returned as base64.
    pub fn screenshot_base64(&mut self) -> Result<String> {
        let s = self.page_session.clone();
        let r = self.cdp.send(
            "Page.captureScreenshot",
            json!({ "format": "png", "captureBeyondViewport": true }),
            Some(&s),
        )?;
        Ok(r.get("data")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    /// Capture a PNG clipped to `#card` if present, else the body content box —
    /// avoids empty space and device-pixel-ratio scaling surprises.
    pub fn screenshot_content_base64(&mut self) -> Result<String> {
        let rect = self.evaluate(
            r#"(() => { const el = document.getElementById('card') || document.body;
                const r = el.getBoundingClientRect();
                return { x: Math.floor(r.x), y: Math.floor(r.y),
                         w: Math.ceil(r.width), h: Math.ceil(r.height) }; })()"#,
        )?;
        let get = |k: &str, d: f64| rect.get(k).and_then(Value::as_f64).unwrap_or(d);
        let s = self.page_session.clone();
        let r = self.cdp.send(
            "Page.captureScreenshot",
            json!({
                "format": "png",
                "captureBeyondViewport": true,
                "clip": { "x": get("x", 0.0), "y": get("y", 0.0), "width": get("w", 1000.0), "height": get("h", 700.0), "scale": 1 }
            }),
            Some(&s),
        )?;
        Ok(r.get("data")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    /// Poll `document.readyState` until complete (or the attempt budget runs out).
    pub fn wait_until_loaded(&mut self, attempts: u32) {
        for _ in 0..attempts {
            if let Ok(v) = self.evaluate("document.readyState") {
                if v.as_str() == Some("complete") {
                    return;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Live leak check: read the public IPv4 and IPv6 the browser actually exits
    /// from, by fetching IPv4-only and IPv6-only echo endpoints from the page.
    pub fn detect_public_ips(&mut self) -> Result<IpReport> {
        let expr = r#"(async () => {
            const get = async (u) => { try {
                const r = await fetch(u, { cache: 'no-store' });
                return r.ok ? (await r.text()).trim() : null;
            } catch (e) { return null; } };
            const [v4, v6] = await Promise.all([
                get('https://api4.ipify.org'),
                get('https://api6.ipify.org'),
            ]);
            return { v4, v6 };
        })()"#;
        let v = self.evaluate(expr)?;
        Ok(IpReport {
            ipv4: v
                .get("v4")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            ipv6: v
                .get("v6")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        })
    }

    /// Mutable access to the CDP client for further commands.
    pub fn cdp(&mut self) -> &mut CdpClient {
        &mut self.cdp
    }

    /// A descriptor other tools (e.g. the Meridian bridge) can consume.
    pub fn endpoint_json(&self) -> Value {
        json!({
            "wsEndpoint": self.ws_endpoint,
            "host": "127.0.0.1",
            "port": self.port,
            "pid": self.pid,
            "userDataDir": self.user_data_dir.to_string_lossy(),
        })
    }

    /// Apply UA/Client-Hints, device metrics, timezone, locale, geolocation,
    /// touch, throttling and the stealth script. Per-command failures are
    /// recorded in `warnings` rather than aborting the launch.
    fn apply_overrides(&mut self, profile: &Profile) -> Result<()> {
        let session = self.page_session.clone();
        let s = Some(session.as_str());
        let fp = &profile.fingerprint;
        let n = &fp.navigator;

        self.soft("Page.enable", json!({}), s);
        self.soft("Network.enable", json!({}), s);

        // User-Agent + full Client-Hints metadata.
        let brands = json!([
            { "brand": "Chromium", "version": n.ua_full_version },
            { "brand": "Google Chrome", "version": n.ua_full_version },
            { "brand": "Not?A_Brand", "version": "99" }
        ]);
        let accept = n.languages.join(",");
        self.soft(
            "Network.setUserAgentOverride",
            json!({
                "userAgent": n.user_agent,
                "acceptLanguage": accept,
                "platform": n.platform,
                "userAgentMetadata": {
                    "brands": brands,
                    "fullVersion": format!("{}.0.0.0", n.ua_full_version),
                    "fullVersionList": [
                        { "brand": "Chromium", "version": format!("{}.0.0.0", n.ua_full_version) },
                        { "brand": "Google Chrome", "version": format!("{}.0.0.0", n.ua_full_version) }
                    ],
                    "platform": n.ua_platform,
                    "platformVersion": n.ua_platform_version,
                    "architecture": n.ua_architecture,
                    "model": n.ua_model,
                    "mobile": n.ua_mobile,
                    "bitness": n.ua_bitness,
                    "wow64": false
                }
            }),
            s,
        );

        // Device metrics (viewport + DPR + mobile flag). In an interactive
        // desktop session, leave the viewport alone so the real window drives
        // layout — otherwise resizing and fullscreen cannot change the page.
        if !(self.responsive && !n.ua_mobile) {
            self.soft(
                "Emulation.setDeviceMetricsOverride",
                json!({
                    "width": fp.screen.inner_width,
                    "height": fp.screen.inner_height,
                    "deviceScaleFactor": fp.screen.device_pixel_ratio,
                    "mobile": n.ua_mobile,
                    "screenWidth": fp.screen.width,
                    "screenHeight": fp.screen.height
                }),
                s,
            );
        }

        self.soft(
            "Emulation.setTimezoneOverride",
            json!({ "timezoneId": profile.geo.timezone }),
            s,
        );
        self.soft(
            "Emulation.setLocaleOverride",
            json!({ "locale": profile.geo.locale }),
            s,
        );
        self.soft(
            "Emulation.setGeolocationOverride",
            json!({
                "latitude": profile.geo.latitude,
                "longitude": profile.geo.longitude,
                "accuracy": profile.geo.accuracy
            }),
            s,
        );
        self.soft(
            "Emulation.setTouchEmulationEnabled",
            json!({ "enabled": n.ua_mobile, "maxTouchPoints": n.max_touch_points.max(1) }),
            s,
        );

        // Network shaping.
        if profile.network.offline {
            self.soft(
                "Network.emulateNetworkConditions",
                json!({ "offline": true, "latency": 0, "downloadThroughput": 0, "uploadThroughput": 0 }),
                s,
            );
        } else if let Some(t) = profile.network.throttle {
            self.soft(
                "Network.emulateNetworkConditions",
                json!({
                    "offline": false,
                    "latency": t.latency_ms,
                    "downloadThroughput": t.download_bps,
                    "uploadThroughput": t.upload_bps
                }),
                s,
            );
        }

        // The stealth bundle, on every new document.
        let script = spoof::render(fp, &profile.geo);
        self.soft(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": script }),
            s,
        );

        Ok(())
    }

    /// Re-apply a profile's identity overrides to the live page (UA, platform,
    /// timezone, locale, metrics, stealth). Used by the app shell to swap
    /// identity without relaunching; take effect fully on the next navigation.
    pub fn reapply_identity(&mut self, profile: &Profile) -> Result<()> {
        self.apply_overrides(profile)
    }

    /// Register an extra script to run on every new document (in addition to the
    /// stealth bundle). It also runs in the *current* document so it applies
    /// immediately.
    pub fn add_init_script(&mut self, source: &str) -> Result<()> {
        let s = self.page_session.clone();
        self.cdp.send(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": source }),
            Some(&s),
        )?;
        // Also evaluate now so an already-open page gets it without a reload.
        let _ = self.evaluate(source);
        Ok(())
    }

    /// Is the browser process still alive?
    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Block until the browser process exits (the user closes the window).
    pub fn wait_for_exit(&mut self) {
        let _ = self.child.wait();
    }

    /// Send a command, demoting any error to a warning.
    fn soft(&mut self, method: &str, params: Value, session: Option<&str>) {
        if let Err(e) = self.cdp.send(method, params, session) {
            self.warnings.push(format!("{method}: {e}"));
        }
    }

    /// Terminate the browser (and remove its user-data dir unless kept).
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if !self.keep_user_data {
            let _ = std::fs::remove_dir_all(&self.user_data_dir);
        }
    }
}

impl Drop for LaunchedBrowser {
    fn drop(&mut self) {
        let _ = self.child.kill();
        if !self.keep_user_data {
            let _ = std::fs::remove_dir_all(&self.user_data_dir);
        }
    }
}

/// Build the full Chromium command line for a profile.
pub fn build_args(
    profile: &Profile,
    opts: &LaunchOptions,
    user_data_dir: &Path,
    port: u16,
) -> Vec<String> {
    let fp = &profile.fingerprint;
    let n = &fp.navigator;
    let sec = &profile.security;
    let mut a: Vec<String> = Vec::new();

    a.push(format!("--user-data-dir={}", user_data_dir.display()));
    a.push(format!("--remote-debugging-port={port}"));
    a.push("--remote-allow-origins=*".into());
    a.push("--no-first-run".into());
    a.push("--no-default-browser-check".into());
    a.push("--no-service-autorun".into());
    a.push("--password-store=basic".into());
    a.push("--use-mock-keychain".into());
    if opts.responsive && !n.ua_mobile {
        // Interactive desktop window: start maximized and let the window size
        // drive the viewport. Mobile profiles keep a fixed device viewport.
        a.push("--start-maximized".into());
    } else {
        a.push(format!(
            "--window-size={},{}",
            fp.screen.inner_width, fp.screen.inner_height
        ));
    }
    a.push(format!("--user-agent={}", n.user_agent));
    a.push(format!("--lang={}", profile.geo.locale));
    a.push(format!("--accept-lang={}", n.languages.join(",")));

    if sec.strip_automation_flags {
        // The single most important anti-bot flag: hide the automation switch.
        a.push("--disable-blink-features=AutomationControlled".into());
    }

    // De-Google: silence Google's background integrations and phone-home paths.
    let mut disabled_features = vec![
        "Translate",
        "TranslateUI",
        "OptimizationHints",
        "OptimizationGuideModelDownloading",
        "InterestFeedContentSuggestions",
        "MediaRouter",
        "DialMediaRouteProvider",
        "AutofillServerCommunication",
        "CalculateNativeWinOcclusion",
        "CertificateTransparencyComponentUpdater",
        "DestroyProfileOnBrowserClose",
        "GlobalMediaControls",
        "ChromeWhatsNewUI",
        "PrivacySandboxSettings4",
    ];

    if sec.disable_telemetry {
        a.push("--disable-sync".into());
        a.push("--disable-domain-reliability".into());
        a.push("--metrics-recording-only".into());
        a.push("--no-pings".into());
        a.push("--disable-component-update".into());
        a.push("--disable-client-side-phishing-detection".into());
        a.push("--safebrowsing-disable-auto-update".into());
    }
    if sec.disable_background_networking {
        a.push("--disable-background-networking".into());
        a.push("--disable-background-timer-throttling".into());
        a.push("--disable-backgrounding-occluded-windows".into());
        a.push("--disable-renderer-backgrounding".into());
    }
    if sec.no_crash_reporter {
        a.push("--disable-breakpad".into());
        a.push("--disable-crash-reporter".into());
        disabled_features.push("Crashpad");
    }

    a.push(format!(
        "--disable-features={}",
        disabled_features.join(",")
    ));

    // Proxy.
    if let Some(proxy) = &profile.proxy {
        a.push(format!("--proxy-server={}", proxy.server_arg()));
        // Do not bypass anything implicitly; route all through the proxy.
        a.push("--proxy-bypass-list=<-loopback>".into());
    }

    // WebRTC local-IP leak protection.
    if sec.block_webrtc_leak {
        if let Some(flag) = profile.network.webrtc.ip_handling_flag() {
            a.push(format!("--force-webrtc-ip-handling-policy={flag}"));
        }
        if matches!(profile.network.webrtc, WebRtcPolicy::DisableAll) {
            a.push("--disable-webrtc".into());
        }
    }

    // Fake camera / microphone (synthesised device, optional file feed).
    a.extend(profile.media.launch_flags());

    if opts.headless {
        a.push("--headless=new".into());
    }

    // Caller-supplied raw flags (e.g. --no-sandbox in a container).
    a.extend(opts.extra_args.iter().cloned());

    // Start URL last.
    let url = profile
        .start_url
        .clone()
        .unwrap_or_else(|| "about:blank".into());
    a.push(url);
    a
}

/// Find a Chromium-family browser binary.
pub fn find_browser() -> Option<PathBuf> {
    // 1) PATH lookup by common names.
    const NAMES: &[&str] = &[
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "brave-browser",
        "microsoft-edge",
        "chrome",
    ];
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in NAMES {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    // 2) Well-known absolute locations (macOS / Windows / Linux).
    const ABSOLUTE: &[&str] = &[
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "C:/Program Files/Google/Chrome/Application/chrome.exe",
        "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
        "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
        "/snap/bin/chromium",
    ];
    ABSOLUTE.iter().map(PathBuf::from).find(|p| p.is_file())
}

fn free_port() -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

fn fresh_user_data_dir(name: &str) -> Result<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("quark-{}-{nanos}", sanitize(name)));
    Ok(dir)
}

/// A stable, reusable profile directory keyed by name. Reusing the same
/// directory is what lets Chromium keep its cookie store, local storage and
/// IndexedDB — i.e. what keeps you logged in across restarts.
pub fn persistent_user_data_dir(name: &str) -> PathBuf {
    let base = dirs_data_home().join("quark").join("profiles");
    base.join(sanitize(name))
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if s.is_empty() {
        "profile".to_string()
    } else {
        s
    }
}

/// Best-effort data home: `$XDG_DATA_HOME`, else `$HOME/.local/share`, else temp.
fn dirs_data_home() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".local").join("share");
        }
    }
    std::env::temp_dir()
}

fn unix_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Build a helpful message from the browser's stderr log and exit status when
/// it failed to expose a DevTools endpoint. Returns `None` if there is nothing
/// useful to add (then the caller keeps the plain timeout error).
fn browser_failure_hint(log_path: &Path, exit: Option<std::process::ExitStatus>) -> Option<String> {
    let log = std::fs::read_to_string(log_path).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines[lines.len().saturating_sub(8)..].join("\n");

    let mut hint = String::new();
    let low = log.to_ascii_lowercase();
    if low.contains("no usable sandbox")
        || low.contains("namespace sandbox")
        || low.contains("setuid sandbox")
    {
        hint.push_str(
            "The browser's sandbox could not start (common on Linux). Pass --no-sandbox \
             (Quark does this automatically for its own downloaded Chrome).\n",
        );
    }
    if low.contains("error while loading shared libraries")
        || low.contains("cannot open shared object")
    {
        hint.push_str(
            "A system library is missing. On Debian/Ubuntu install Chrome's deps, e.g.:\n  \
             sudo apt-get install -y libnss3 libatk-bridge2.0-0 libgtk-3-0 libgbm1 libasound2\n",
        );
    }
    if let Some(status) = exit {
        hint.push_str(&format!("The browser process exited early ({status}).\n"));
    }
    if tail.trim().is_empty() && hint.is_empty() {
        return None;
    }
    if !tail.trim().is_empty() {
        hint.push_str("\nBrowser output:\n");
        hint.push_str(tail.trim());
    }
    Some(hint)
}

fn connect_cdp(host: &str, port: u16, timeout: Duration) -> Result<(String, CdpClient)> {
    let deadline = Instant::now() + timeout;
    loop {
        match quark_cdp::browser_ws_url(host, port) {
            Ok(url) => match CdpClient::connect_url(&url) {
                Ok(client) => return Ok((url, client)),
                Err(_) if Instant::now() < deadline => {}
                Err(e) => return Err(e.into()),
            },
            Err(_) if Instant::now() < deadline => {}
            Err(_) => return Err(LaunchError::CdpTimeout(port)),
        }
        std::thread::sleep(Duration::from_millis(150));
        if Instant::now() >= deadline {
            return Err(LaunchError::CdpTimeout(port));
        }
    }
}

/// Fallback: read `DevToolsActivePort` from a user-data dir (first line = port).
pub fn read_devtools_port(user_data_dir: &Path) -> Option<u16> {
    let file = std::fs::File::open(user_data_dir.join("DevToolsActivePort")).ok()?;
    let mut reader = BufReader::new(file);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    first.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_hint_detects_sandbox_and_missing_libs() {
        let dir = std::env::temp_dir().join(format!("quark-hint-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("err.log");

        std::fs::write(
            &log,
            "Foo\n[ERROR] No usable sandbox! Update your kernel\nBar",
        )
        .unwrap();
        let h = browser_failure_hint(&log, None).unwrap();
        assert!(h.contains("--no-sandbox"), "sandbox hint: {h}");
        assert!(h.contains("No usable sandbox"), "includes browser output");

        std::fs::write(
            &log,
            "error while loading shared libraries: libnss3.so: cannot open",
        )
        .unwrap();
        let h = browser_failure_hint(&log, None).unwrap();
        assert!(h.contains("libnss3"), "missing-lib hint: {h}");

        // Nothing useful + no exit => None.
        std::fs::write(&log, "").unwrap();
        assert!(browser_failure_hint(&log, None).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
