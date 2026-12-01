//! `quark app` — the standalone, double-click browser shell.
//!
//! Launches a hardened Quark browser and injects an **integrated toolbar** into
//! every page (shadow DOM, English UI). A tiny local HTTP control server backs
//! the toolbar and a dashboard home page, so the user can browse, swap identity,
//! toggle WebRTC/IP-stack, run leak/traffic checks and manage the session —
//! without touching a terminal. The toolbar is intentionally only present in
//! this app mode, never in `quark launch` stealth automation.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use quark_core::device::{DeviceKind, Os};
use quark_core::network::{IpVersion, WebRtcPolicy};
use quark_core::{generate, Profile};
use quark_launch::{IpReport, LaunchOptions, LaunchedBrowser};
use serde_json::{json, Value};

const PANEL_HTML: &str = include_str!("../assets/panel.html");
const TOOLBAR_JS: &str = include_str!("../assets/toolbar.js");

/// Options for the app shell (mostly initial identity defaults).
pub struct AppOptions {
    pub os: String,
    pub device: String,
    pub country: String,
    pub seed: Option<u64>,
    pub executable: Option<PathBuf>,
    pub no_sandbox: bool,
    pub headless: bool,
    pub fake_media: bool,
    pub session_path: PathBuf,
    pub extra_args: Vec<String>,
}

/// The shared, mutable app state the server threads act on.
struct App {
    browser: LaunchedBrowser,
    settings: Settings,
    session_path: PathBuf,
    base: String,
    last_ips: IpReport,
}

#[derive(Clone)]
struct Settings {
    os: String,
    device: String,
    country: String,
    seed: u64,
    webrtc: String,
    ip_version: String,
}

fn parse_os(s: &str) -> Os {
    match s.to_ascii_lowercase().as_str() {
        "macos" => Os::MacOs,
        "linux" => Os::Linux,
        "android" => Os::Android,
        "ios" => Os::Ios,
        _ => Os::Windows,
    }
}
fn parse_device(s: &str) -> DeviceKind {
    match s.to_ascii_lowercase().as_str() {
        "mobile" => DeviceKind::Mobile,
        "tablet" => DeviceKind::Tablet,
        _ => DeviceKind::Desktop,
    }
}
fn parse_webrtc(s: &str) -> WebRtcPolicy {
    match s {
        "default" => WebRtcPolicy::Default,
        "disable-all" => WebRtcPolicy::DisableAll,
        _ => WebRtcPolicy::DisableNonProxiedUdp,
    }
}
fn parse_ipv(s: &str) -> IpVersion {
    match s {
        "v4" => IpVersion::V4,
        "v6" => IpVersion::V6,
        _ => IpVersion::Dual,
    }
}

impl Settings {
    fn to_profile(&self) -> Profile {
        // Keep OS and device coherent so the UI can't request an impossible
        // identity (e.g. macOS on a phone): a mobile/tablet device without a
        // mobile OS becomes Android; a desktop with a mobile OS becomes Windows.
        let device = parse_device(&self.device);
        let mut os = parse_os(&self.os);
        let mobile_os = matches!(os, Os::Android | Os::Ios);
        match device {
            DeviceKind::Mobile | DeviceKind::Tablet if !mobile_os => os = Os::Android,
            DeviceKind::Desktop if mobile_os => os = Os::Windows,
            _ => {}
        }
        let mut p = generate::profile(
            "quark-app",
            os,
            device,
            crate::resolve_geo(&self.country),
            self.seed,
        );
        p.network.webrtc = parse_webrtc(&self.webrtc);
        p.network.ip_version = parse_ipv(&self.ip_version);
        p
    }
    fn as_json(&self) -> Value {
        json!({
            "os": self.os, "device": self.device, "country": self.country,
            "seed": self.seed, "webrtc": self.webrtc, "ipVersion": self.ip_version,
        })
    }
}

/// Launch the app shell and block until the user closes the browser.
pub fn run(opts: AppOptions) -> Result<()> {
    let (app, base) = start(opts)?;
    eprintln!("Quark is running. Control panel: {base}  (close the browser window to quit)");
    // Wait for the user to close the browser.
    loop {
        {
            let mut a = app.lock().unwrap();
            if !a.browser.is_running() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    eprintln!("Quark: browser closed, shutting down.");
    Ok(())
}

/// Start the browser + control server and return the shared state and base URL,
/// without blocking. `run` adds the wait-for-close loop; tests use this directly.
fn start(opts: AppOptions) -> Result<(Arc<Mutex<App>>, String)> {
    // The control server binds first so we know the port for the toolbar/home.
    let listener = TcpListener::bind("127.0.0.1:0").context("binding control server")?;
    let port = listener.local_addr()?.port();
    let base = format!("http://127.0.0.1:{port}");

    let settings = Settings {
        os: opts.os.clone(),
        device: opts.device.clone(),
        country: opts.country.clone(),
        seed: opts.seed.unwrap_or_else(crate::random_seed),
        webrtc: "disable-non-proxied-udp".to_string(),
        ip_version: "dual".to_string(),
    };
    let mut profile = settings.to_profile();
    if opts.fake_media {
        profile.media = quark_core::media::MediaPolicy::fake();
    }

    let mut extra_args = opts.extra_args.clone();
    if opts.no_sandbox {
        extra_args.push("--no-sandbox".to_string());
    }
    let launch_opts = LaunchOptions {
        executable: opts.executable.clone(),
        headless: opts.headless,
        extra_args,
        auto_download: true,
        ..Default::default()
    };

    eprintln!("Quark: starting the browser…");
    let mut browser = LaunchedBrowser::launch(&profile, &launch_opts).context("launching browser")?;
    // Inject the integrated toolbar on every page.
    let toolbar = TOOLBAR_JS.replace("__QUARK_BASE__", &base);
    browser.add_init_script(&toolbar).context("injecting toolbar")?;

    let app = Arc::new(Mutex::new(App {
        browser,
        settings,
        session_path: opts.session_path,
        base: base.clone(),
        last_ips: IpReport::default(),
    }));

    // Serve the API + dashboard BEFORE navigating, so the first load succeeds.
    {
        let app = app.clone();
        std::thread::spawn(move || serve(listener, app));
    }
    app.lock().unwrap().browser.navigate(&format!("{base}/")).context("opening dashboard")?;

    Ok((app, base))
}

fn serve(listener: TcpListener, app: Arc<Mutex<App>>) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let app = app.clone();
        std::thread::spawn(move || {
            let _ = handle(stream, app);
        });
    }
}

struct Req {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Option<Req> {
    let reader = BufReader::new(stream.try_clone().ok()?);
    parse_request(reader)
}

/// Parse an HTTP/1.1 request (request line, headers, and a Content-Length body)
/// from any buffered reader. Separated out so it is unit-testable.
fn parse_request<R: BufRead>(mut reader: R) -> Option<Req> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut content_length = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).ok()? == 0 {
            break;
        }
        let t = h.trim_end();
        if t.is_empty() {
            break;
        }
        if let Some(v) = t.to_ascii_lowercase().strip_prefix("content-length:") {
            content_length = v.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body).ok()?;
    }
    Some(Req { method, path, body })
}

fn handle(mut stream: TcpStream, app: Arc<Mutex<App>>) -> std::io::Result<()> {
    let Some(req) = read_request(&mut stream) else {
        return Ok(());
    };
    let route = req.path.split('?').next().unwrap_or("/");
    let (status, ctype, body): (&str, &str, Vec<u8>) = match (req.method.as_str(), route) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", PANEL_HTML.as_bytes().to_vec()),
        ("GET", "/toolbar.js") => {
            let base = app.lock().unwrap().base.clone();
            let js = TOOLBAR_JS.replace("__QUARK_BASE__", &base);
            ("200 OK", "application/javascript; charset=utf-8", js.into_bytes())
        }
        ("GET", "/api/state") => json_resp(api_state(&app)),
        ("POST", "/api/identity") => json_resp(api_identity(&app, &req.body)),
        ("POST", "/api/verify") => json_resp(api_verify(&app)),
        ("POST", "/api/leak") => json_resp(api_leak(&app)),
        ("POST", "/api/session") => json_resp(api_session(&app, &req.body)),
        _ => ("404 Not Found", "text/plain", b"not found".to_vec()),
    };

    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}

fn json_resp(v: Value) -> (&'static str, &'static str, Vec<u8>) {
    (
        "200 OK",
        "application/json; charset=utf-8",
        serde_json::to_vec(&v).unwrap_or_default(),
    )
}

fn api_state(app: &Arc<Mutex<App>>) -> Value {
    let a = app.lock().unwrap();
    let identity = format!(
        "{} {} · {} · {}",
        a.settings.os, a.settings.device, a.settings.country.to_uppercase(), a.browser.device_digest
    );
    json!({
        "identity": identity,
        "ipv4": a.last_ips.ipv4,
        "ipv6": a.last_ips.ipv6,
        "dualStack": a.last_ips.is_dual_stack(),
        "proxy": Value::Null,
        "settings": a.settings.as_json(),
    })
}

fn api_identity(app: &Arc<Mutex<App>>, body: &[u8]) -> Value {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let mut a = app.lock().unwrap();
    let s = &mut a.settings;
    if let Some(x) = v.get("os").and_then(Value::as_str) { s.os = x.to_string(); }
    if let Some(x) = v.get("device").and_then(Value::as_str) { s.device = x.to_string(); }
    if let Some(x) = v.get("country").and_then(Value::as_str) { s.country = x.to_string(); }
    if let Some(x) = v.get("webrtc").and_then(Value::as_str) { s.webrtc = x.to_string(); }
    if let Some(x) = v.get("ipVersion").and_then(Value::as_str) { s.ip_version = x.to_string(); }
    match v.get("seed").and_then(Value::as_u64) {
        Some(x) => s.seed = x,
        None => s.seed = crate::random_seed(),
    }
    let profile = a.settings.to_profile();
    let summary = format!(
        "{} {} · {} · seed {}",
        a.settings.os, a.settings.device, a.settings.country.to_uppercase(), a.settings.seed
    );
    match a.browser.reapply_identity(&profile) {
        Ok(()) => json!({ "ok": true, "summary": summary }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

fn api_verify(app: &Arc<Mutex<App>>) -> Value {
    let mut a = app.lock().unwrap();
    match a.browser.traffic_trace() {
        Ok(t) => json!({
            "ok": true, "status": t.status, "protocol": t.protocol, "tls": t.tls,
            "handshakeOk": t.handshake_ok(), "ttfbMs": t.ttfb_ms,
            "transferSize": t.transfer_size, "resourceBytes": t.resource_bytes,
            "resourceCount": t.resource_count, "verified": t.verified(),
        }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

fn api_leak(app: &Arc<Mutex<App>>) -> Value {
    let mut a = app.lock().unwrap();
    match a.browser.detect_public_ips() {
        Ok(r) => {
            a.last_ips = r.clone();
            json!({ "ok": true, "ipv4": r.ipv4, "ipv6": r.ipv6, "dualStack": r.is_dual_stack() })
        }
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

fn api_session(app: &Arc<Mutex<App>>, body: &[u8]) -> Value {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let action = v.get("action").and_then(Value::as_str).unwrap_or("");
    let mut a = app.lock().unwrap();
    let path = a.session_path.clone();
    let res = match action {
        "save" => a.browser.save_session(&path),
        "load" => a.browser.load_session(&path),
        _ => return json!({ "ok": false, "error": "unknown action" }),
    };
    match res {
        Ok(n) => json!({ "ok": true, "count": n }),
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parses_get_request() {
        let raw = b"GET /api/state?x=1 HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let req = parse_request(Cursor::new(raw.to_vec())).unwrap();
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/api/state?x=1");
        assert!(req.body.is_empty());
    }

    #[test]
    fn parses_post_body_by_content_length() {
        let raw = b"POST /api/identity HTTP/1.1\r\nContent-Length: 13\r\n\r\n{\"os\":\"mac\"}!";
        let req = parse_request(Cursor::new(raw.to_vec())).unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/api/identity");
        assert_eq!(req.body.len(), 13);
        assert!(req.body.starts_with(b"{\"os\":\"mac\"}"));
    }

    #[test]
    fn settings_map_to_a_consistent_profile() {
        let s = Settings {
            os: "macos".into(), device: "desktop".into(), country: "DE".into(),
            seed: 42, webrtc: "disable-all".into(), ip_version: "v4".into(),
        };
        let p = s.to_profile();
        assert_eq!(p.network.webrtc, WebRtcPolicy::DisableAll);
        assert_eq!(p.network.ip_version, IpVersion::V4);
        // The generated identity is internally consistent.
        assert!(quark_core::consistency::is_valid(&p), "profile must be consistent");
    }

    #[test]
    fn parsers_default_safely() {
        assert_eq!(parse_os("weird"), Os::Windows);
        assert_eq!(parse_device("weird"), DeviceKind::Desktop);
        assert_eq!(parse_webrtc("weird"), WebRtcPolicy::DisableNonProxiedUdp);
        assert_eq!(parse_ipv("weird"), IpVersion::Dual);
    }

    /// Full app shell against a real browser: start it, drive the control API
    /// over HTTP, and assert it responds. Requires QUARK_TEST_BROWSER and a real
    /// (non-sandboxed) environment that permits a browser + a loopback server in
    /// one process; run explicitly with `--ignored`.
    #[test]
    #[ignore = "needs a real browser and an unsandboxed env; run with --ignored"]
    fn app_server_answers_over_http() {
        let Ok(exe) = std::env::var("QUARK_TEST_BROWSER") else {
            eprintln!("skipping app e2e: set QUARK_TEST_BROWSER");
            return;
        };
        let opts = AppOptions {
            os: "windows".into(), device: "desktop".into(), country: "US".into(),
            seed: Some(7), executable: Some(exe.into()), no_sandbox: true, headless: true,
            fake_media: false, session_path: std::env::temp_dir().join("quark-app-test.json"),
            extra_args: vec!["--disable-gpu".into()],
        };
        let (app, base) = start(opts).expect("start app");

        let get = |path: &str| http_get(&base, path);
        // Dashboard served.
        assert!(get("/").contains("Quark Browser"), "dashboard HTML");
        // Toolbar has the base URL substituted in.
        assert!(get("/toolbar.js").contains(&base), "toolbar base injected");
        // State reports the identity.
        let state = get("/api/state");
        assert!(state.contains("\"identity\""), "state has identity: {state}");
        // Swap identity via the API.
        let r = http_post(&base, "/api/identity", "{\"os\":\"android\",\"device\":\"mobile\",\"country\":\"DE\",\"seed\":99}");
        assert!(r.contains("\"ok\":true"), "identity applied: {r}");

        app.lock().unwrap().browser.kill();
    }

    #[cfg(test)]
    fn http_get(base: &str, path: &str) -> String {
        raw_http(base, &format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"))
    }
    #[cfg(test)]
    fn http_post(base: &str, path: &str, body: &str) -> String {
        raw_http(
            base,
            &format!(
                "POST {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            ),
        )
    }
    #[cfg(test)]
    fn raw_http(base: &str, req: &str) -> String {
        use std::io::{Read, Write};
        let addr = base.trim_start_matches("http://");
        let mut s = std::net::TcpStream::connect(addr).expect("connect control server");
        s.write_all(req.as_bytes()).unwrap();
        let mut buf = String::new();
        s.read_to_string(&mut buf).unwrap();
        buf.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or(buf)
    }
}
