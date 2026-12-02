//! Tests for the command-line Quark builds — pure, no browser required.

use std::path::Path;

use quark_core::device::{DeviceKind, Os};
use quark_core::generate;
use quark_core::geo::Geo;
use quark_core::proxy::{Proxy, ProxyScheme};
use quark_launch::{build_args, LaunchOptions};

fn args_for(mut mutate: impl FnMut(&mut quark_core::Profile)) -> Vec<String> {
    let mut profile = generate::profile("t", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 1);
    mutate(&mut profile);
    let opts = LaunchOptions::default();
    build_args(&profile, &opts, Path::new("/tmp/quark-test"), 9222)
}

#[test]
fn has_core_flags() {
    let a = args_for(|_| {});
    assert!(a.iter().any(|f| f.starts_with("--user-data-dir=")));
    assert!(a.contains(&"--remote-debugging-port=9222".to_string()));
    assert!(a.iter().any(|f| f.starts_with("--user-agent=")));
    assert!(a.iter().any(|f| f.starts_with("--window-size=")));
    // Start URL is last.
    assert_eq!(a.last().unwrap(), "about:blank");
}

#[test]
fn responsive_desktop_maximizes_instead_of_fixing_size() {
    let profile = generate::profile("t", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 1);
    let mut opts = LaunchOptions::default();
    opts.responsive = true;
    let a = build_args(&profile, &opts, Path::new("/tmp/quark-test"), 9222);
    assert!(a.contains(&"--start-maximized".to_string()));
    assert!(!a.iter().any(|f| f.starts_with("--window-size=")));
}

#[test]
fn responsive_mobile_keeps_fixed_viewport() {
    let profile = generate::profile("t", Os::Android, DeviceKind::Mobile, Geo::new_york(), 1);
    let mut opts = LaunchOptions::default();
    opts.responsive = true;
    let a = build_args(&profile, &opts, Path::new("/tmp/quark-test"), 9222);
    assert!(a.iter().any(|f| f.starts_with("--window-size=")));
    assert!(!a.contains(&"--start-maximized".to_string()));
}

#[test]
fn strips_automation_signal() {
    let a = args_for(|_| {});
    assert!(a.contains(&"--disable-blink-features=AutomationControlled".to_string()));
    // We must never add the automation switch that marks the browser.
    assert!(!a.iter().any(|f| f.contains("--enable-automation")));
}

#[test]
fn de_googles_when_telemetry_disabled() {
    let a = args_for(|_| {});
    assert!(a.contains(&"--disable-sync".to_string()));
    assert!(a.contains(&"--disable-component-update".to_string()));
    assert!(a
        .iter()
        .any(|f| f.starts_with("--disable-features=") && f.contains("Translate")));
}

#[test]
fn includes_proxy_when_set() {
    let a = args_for(|p| {
        p.proxy = Some(Proxy {
            scheme: ProxyScheme::Socks5,
            host: "2001:db8::5".into(),
            port: 1080,
            username: None,
            password: None,
            expected_geo: None,
        });
    });
    assert!(a.contains(&"--proxy-server=socks5://[2001:db8::5]:1080".to_string()));
    assert!(a.contains(&"--proxy-bypass-list=<-loopback>".to_string()));
}

#[test]
fn webrtc_leak_flag_present_by_default() {
    let a = args_for(|_| {});
    assert!(a.contains(&"--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_string()));
}

#[test]
fn respects_security_off_switches() {
    let a = args_for(|p| {
        p.security.strip_automation_flags = false;
        p.security.disable_telemetry = false;
    });
    assert!(!a.contains(&"--disable-blink-features=AutomationControlled".to_string()));
    assert!(!a.contains(&"--disable-sync".to_string()));
}

#[test]
fn headless_and_extra_args_appended_before_url() {
    let profile = generate::profile("t", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 1);
    let opts = LaunchOptions {
        headless: true,
        extra_args: vec!["--no-sandbox".into()],
        ..Default::default()
    };
    let a = build_args(&profile, &opts, Path::new("/tmp/q"), 9333);
    assert!(a.contains(&"--headless=new".to_string()));
    let ns = a.iter().position(|f| f == "--no-sandbox").unwrap();
    let url = a.iter().position(|f| f == "about:blank").unwrap();
    assert!(ns < url, "extra args must come before the start URL");
}
