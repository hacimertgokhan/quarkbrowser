//! A/B test: the SAME page, read from a vanilla browser (A) and a Quark-launched
//! browser (B). Proves Quark actually changes the observable fingerprint and
//! neutralises automation signals, while staying internally consistent.
//!
//! Skipped unless `QUARK_TEST_BROWSER` points at a Chromium-family binary.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use quark_cdp::CdpClient;
use quark_core::device::{DeviceKind, Os};
use quark_core::generate;
use quark_core::geo::Geo;
use quark_launch::{LaunchOptions, LaunchedBrowser};
use serde_json::{json, Value};

const COLLECT: &str = r#"(() => ({
    webdriver: navigator.webdriver,
    platform: navigator.platform,
    ua: navigator.userAgent,
    cores: navigator.hardwareConcurrency,
    plugins: navigator.plugins.length,
    gl: (() => { try {
        const c = document.createElement('canvas');
        const g = c.getContext('webgl') || c.getContext('experimental-webgl');
        const e = g.getExtension('WEBGL_debug_renderer_info');
        return g.getParameter(e.UNMASKED_VENDOR_WEBGL);
    } catch (err) { return null; } })()
}))()"#;

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// A = vanilla: raw Chrome, no Quark overrides.
fn collect_vanilla(exe: &str) -> (Value, Child, PathBuf) {
    let port = free_port();
    let dir = std::env::temp_dir().join(format!("quark-ab-vanilla-{}", std::process::id()));
    let child = Command::new(exe)
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            &format!("--user-data-dir={}", dir.display()),
            &format!("--remote-debugging-port={port}"),
            "about:blank",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn vanilla chrome");

    // Wait for the endpoint.
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut cdp = loop {
        match CdpClient::connect_browser("127.0.0.1", port) {
            Ok(c) => break c,
            Err(_) if Instant::now() < deadline => sleep(Duration::from_millis(150)),
            Err(e) => panic!("vanilla CDP: {e}"),
        }
    };
    let session = cdp.attach_first_page().expect("attach vanilla");
    let s = Some(session.as_str());
    cdp.send(
        "Page.navigate",
        json!({ "url": "data:text/html,<html><body>ab</body></html>" }),
        s,
    )
    .unwrap();
    sleep(Duration::from_millis(400));
    let res = cdp
        .send(
            "Runtime.evaluate",
            json!({ "expression": COLLECT, "returnByValue": true }),
            s,
        )
        .unwrap();
    let value = res.pointer("/result/value").cloned().unwrap_or(Value::Null);
    (value, child, dir)
}

#[test]
fn ab_quark_vs_vanilla() {
    let Ok(exe) = std::env::var("QUARK_TEST_BROWSER") else {
        eprintln!("skipping A/B: set QUARK_TEST_BROWSER");
        return;
    };

    // --- A: vanilla ---
    let (a, mut a_child, a_dir) = collect_vanilla(&exe);

    // --- B: Quark (a Windows desktop identity) ---
    let profile = generate::profile("ab", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 11);
    let opts = LaunchOptions {
        executable: Some(exe.into()),
        headless: true,
        extra_args: vec!["--no-sandbox".into(), "--disable-gpu".into()],
        ..Default::default()
    };
    let mut quark = LaunchedBrowser::launch(&profile, &opts).expect("launch quark");
    quark
        .navigate("data:text/html,<html><body>ab</body></html>")
        .unwrap();
    // let the init script run
    let mut b = Value::Null;
    for _ in 0..40 {
        if let Ok(v) = quark.evaluate(COLLECT) {
            if v.get("platform").and_then(Value::as_str) == Some("Win32") {
                b = v;
                break;
            }
        }
        sleep(Duration::from_millis(100));
    }
    quark.kill();
    let _ = a_child.kill();
    let _ = a_child.wait();
    let _ = std::fs::remove_dir_all(&a_dir);

    eprintln!("A (vanilla): {a}");
    eprintln!("B (quark):   {b}");

    assert!(
        !b.is_null(),
        "Quark page never reported the spoofed identity"
    );

    // webdriver must be false under Quark (regardless of the vanilla default).
    assert_eq!(
        b["webdriver"],
        json!(false),
        "Quark must keep webdriver false"
    );

    // Decisive A/B contrasts — the fingerprint genuinely changed:
    assert_ne!(a["platform"], b["platform"], "platform must differ");
    assert_eq!(b["platform"], json!("Win32"));
    assert_ne!(a["cores"], b["cores"], "core count should differ");
    assert_eq!(
        b["cores"],
        json!(profile.fingerprint.navigator.hardware_concurrency)
    );
    assert_ne!(a["gl"], b["gl"], "WebGL vendor should differ");
    assert_eq!(b["gl"], json!(profile.fingerprint.webgl.vendor));

    // Headless is hidden: vanilla leaks "HeadlessChrome", Quark does not.
    assert!(a["ua"].as_str().unwrap().contains("Linux"));
    assert!(a["ua"].as_str().unwrap().contains("HeadlessChrome"));
    assert!(b["ua"].as_str().unwrap().contains("Windows"));
    assert!(
        !b["ua"].as_str().unwrap().contains("Headless"),
        "Quark must hide HeadlessChrome"
    );

    // Plugin array is present (real Chrome ships the PDF viewer set).
    assert!(
        b["plugins"].as_u64().unwrap() >= 1,
        "Quark should expose plugins"
    );
}
