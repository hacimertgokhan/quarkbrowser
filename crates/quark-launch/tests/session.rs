//! Live session-persistence test: prove a login survives a full restart and
//! that the same profile seed is seen as the *same device*.
//!
//! Skipped unless `QUARK_TEST_BROWSER` points at a Chromium-family binary.

use std::path::PathBuf;

use quark_core::device::{DeviceKind, Os};
use quark_core::generate;
use quark_core::geo::Geo;
use quark_core::session::{device_digest, CookieJar};
use quark_launch::{LaunchOptions, LaunchedBrowser};
use serde_json::json;

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("quark-sess-{}-{}", name, std::process::id()))
}

#[test]
fn session_survives_restart_and_is_one_device() {
    let Ok(exe) = std::env::var("QUARK_TEST_BROWSER") else {
        eprintln!("skipping session test: set QUARK_TEST_BROWSER");
        return;
    };

    let profile = generate::profile("sess", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 5);
    let expected_device = device_digest(&profile);

    let data_dir = scratch("data");
    let jar_path = scratch("jar").with_extension("json");
    let _ = std::fs::remove_dir_all(&data_dir);
    let _ = std::fs::remove_file(&jar_path);

    let opts = LaunchOptions {
        executable: Some(exe.clone().into()),
        headless: true,
        keep_user_data: true,
        user_data_dir: Some(data_dir.clone()),
        extra_args: vec!["--no-sandbox".into(), "--disable-gpu".into()],
        ..Default::default()
    };

    // --- Run 1: land on a real origin, plant a "login" cookie, save session ---
    {
        let mut b = LaunchedBrowser::launch(&profile, &opts).expect("launch 1");
        assert_eq!(b.device_digest, expected_device, "device digest is seed-stable");
        // A page on example.com so the cookie has a valid secure origin.
        b.navigate("https://example.com/").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1200));
        // Plant a Google-style auth pair so holds_google_login() can see it.
        b.set_cookies(json!([
            { "name": "SID", "value": "live-sid", "domain": ".google.com", "path": "/",
              "secure": true, "httpOnly": true, "sameSite": "None", "expires": 4102444800.0 },
            { "name": "__Secure-1PSID", "value": "live-1psid", "domain": ".google.com", "path": "/",
              "secure": true, "httpOnly": true, "sameSite": "None", "expires": 4102444800.0 },
            { "name": "__Secure-1PSIDTS", "value": "live-ts", "domain": ".google.com", "path": "/",
              "secure": true, "httpOnly": true, "sameSite": "None", "expires": 4102444800.0 },
        ]))
        .unwrap();
        let n = b.save_session(&jar_path).expect("save session");
        assert!(n >= 3, "jar stored the planted cookies (got {n})");
        b.kill();
    }

    // The jar on disk carries the device stamp and a live Google login.
    let jar = CookieJar::load(&jar_path).expect("load jar");
    assert_eq!(jar.device.as_deref(), Some(expected_device.as_str()));
    assert!(jar.holds_google_login(), "jar shows a live Google login");

    // --- Run 2: fresh browser, restore the session, verify cookies are back ---
    {
        let mut b = LaunchedBrowser::launch(&profile, &opts).expect("launch 2");
        assert_eq!(b.device_digest, expected_device, "still the same device");
        assert_eq!(
            b.session_device_matches(&jar),
            Some(true),
            "restored jar matches this device"
        );
        let restored = b.load_session(&jar_path).expect("load session");
        assert!(restored >= 3, "restored the cookies (got {restored})");

        let back = b.export_cookies().unwrap();
        assert!(
            back.holds_google_login(),
            "login present in the fresh browser after restore"
        );
        b.kill();
    }

    // --- A different seed must NOT match this device (no cross-device reuse) ---
    let other = generate::profile("sess", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 999);
    assert_ne!(
        device_digest(&other),
        expected_device,
        "a different seed is a different device"
    );
    assert_eq!(jar.device_matches(&device_digest(&other)), Some(false));

    // Keep artifacts for the README demo when asked.
    if let Ok(dest) = std::env::var("QUARK_KEEP_JAR") {
        let _ = std::fs::copy(&jar_path, &dest);
        eprintln!("kept jar at {dest}");
    }

    let _ = std::fs::remove_dir_all(&data_dir);
    let _ = std::fs::remove_file(&jar_path);
}
