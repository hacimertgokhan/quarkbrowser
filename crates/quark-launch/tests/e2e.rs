//! End-to-end: launch a real browser and verify, from inside a live page, that
//! the fingerprint overrides and the anti-automation stealth actually took hold.
//!
//! Skipped unless `QUARK_TEST_BROWSER` points at a Chromium-family binary:
//!
//! ```bash
//! QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test e2e -- --nocapture
//! ```

use std::thread::sleep;
use std::time::Duration;

use quark_core::device::{DeviceKind, Os};
use quark_core::generate;
use quark_core::geo::Geo;
use quark_launch::{LaunchOptions, LaunchedBrowser};
use serde_json::{json, Value};

#[test]
fn spoofing_takes_effect_in_a_live_page() {
    let Ok(exe) = std::env::var("QUARK_TEST_BROWSER") else {
        eprintln!("skipping e2e: set QUARK_TEST_BROWSER to a chrome/chromium binary");
        return;
    };

    let profile = generate::profile("e2e", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 42);
    let expected_ua = profile.fingerprint.navigator.user_agent.clone();
    let expected_cores = profile.fingerprint.navigator.hardware_concurrency;
    let expected_gl_vendor = profile.fingerprint.webgl.vendor.clone();

    let opts = LaunchOptions {
        executable: Some(exe.into()),
        headless: true,
        extra_args: vec!["--no-sandbox".into(), "--disable-gpu".into()],
        ..Default::default()
    };

    let mut browser = LaunchedBrowser::launch(&profile, &opts).expect("launch");
    assert!(
        browser.warnings.is_empty(),
        "unexpected override warnings: {:?}",
        browser.warnings
    );

    let session = browser.cdp().attach_first_page().expect("attach");
    let s = Some(session.as_str());
    browser.cdp().send("Page.enable", json!({}), s).ok();
    browser
        .cdp()
        .send(
            "Page.navigate",
            json!({ "url": "data:text/html,<html><body>quark</body></html>" }),
            s,
        )
        .expect("navigate");

    // The init script runs on the new document; retry until it has.
    let expr = r#"(() => ({
        webdriver: navigator.webdriver,
        platform: navigator.platform,
        cores: navigator.hardwareConcurrency,
        ua: navigator.userAgent,
        gl: (() => { try {
            const c = document.createElement('canvas');
            const g = c.getContext('webgl') || c.getContext('experimental-webgl');
            const e = g.getExtension('WEBGL_debug_renderer_info');
            return g.getParameter(e.UNMASKED_VENDOR_WEBGL);
        } catch (err) { return 'ERR:' + err; } })()
    }))()"#;

    let mut got = Value::Null;
    for _ in 0..40 {
        let res = browser.cdp().send(
            "Runtime.evaluate",
            json!({ "expression": expr, "returnByValue": true }),
            s,
        );
        if let Ok(v) = res {
            if let Some(val) = v.pointer("/result/value") {
                if val.get("platform").and_then(Value::as_str) == Some("Win32") {
                    got = val.clone();
                    break;
                }
            }
        }
        sleep(Duration::from_millis(100));
    }

    browser.kill();

    assert!(!got.is_null(), "page never reported the spoofed identity");
    // navigator.webdriver must be false — proves the anti-automation patch ran
    // (a remote-debugged Chrome defaults this to true).
    assert_eq!(got["webdriver"], json!(false), "webdriver not neutralised");
    assert_eq!(got["platform"], json!("Win32"));
    assert_eq!(got["cores"], json!(expected_cores));
    assert_eq!(got["ua"], json!(expected_ua));
    assert_eq!(
        got["gl"],
        json!(expected_gl_vendor),
        "WebGL UNMASKED_VENDOR not spoofed"
    );
    eprintln!("e2e OK: {got}");
}
