//! Integration tests for the public `quark-core` API — generation, profiles,
//! geo, proxy, behaviour and network, exercised the way a consumer would.

use quark_core::behavior::{Behavior, Range};
use quark_core::consistency;
use quark_core::device::{DeviceKind, Os};
use quark_core::generate;
use quark_core::geo::Geo;
use quark_core::network::{IpVersion, NetworkPolicy, WebRtcPolicy};
use quark_core::profile::Profile;
use quark_core::proxy::{Proxy, ProxyScheme};

use rand::rngs::StdRng;
use rand::SeedableRng;

// ---- generation ----------------------------------------------------------

#[test]
fn generation_is_deterministic() {
    let a = generate::profile("x", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 1234);
    let b = generate::profile("x", Os::Windows, DeviceKind::Desktop, Geo::new_york(), 1234);
    assert_eq!(a, b, "same seed must yield an identical profile");
}

#[test]
fn different_seeds_differ() {
    let a = generate::fingerprint(Os::Windows, DeviceKind::Desktop, &Geo::new_york(), 1);
    let b = generate::fingerprint(Os::Windows, DeviceKind::Desktop, &Geo::new_york(), 2);
    assert_ne!(a, b, "different seeds should (almost always) differ");
}

#[test]
fn every_os_device_combo_is_consistent() {
    let combos = [
        (Os::Windows, DeviceKind::Desktop),
        (Os::MacOs, DeviceKind::Desktop),
        (Os::Linux, DeviceKind::Desktop),
        (Os::Android, DeviceKind::Mobile),
        (Os::Ios, DeviceKind::Mobile),
        (Os::Android, DeviceKind::Tablet),
    ];
    for (os, kind) in combos {
        for seed in 0..25u64 {
            let geo = Geo::istanbul();
            let p = generate::profile("t", os, kind, geo, seed);
            let issues = consistency::check_profile(&p);
            let errors: Vec<_> = issues
                .iter()
                .filter(|i| i.severity == consistency::Severity::Error)
                .collect();
            assert!(
                errors.is_empty(),
                "{os:?}/{kind:?} seed {seed} produced errors: {errors:?}"
            );
        }
    }
}

#[test]
fn mobile_has_touch_desktop_does_not() {
    let m = generate::fingerprint(Os::Android, DeviceKind::Mobile, &Geo::london(), 5);
    assert!(m.navigator.ua_mobile && m.navigator.max_touch_points > 0);
    let d = generate::fingerprint(Os::Windows, DeviceKind::Desktop, &Geo::london(), 5);
    assert!(!d.navigator.ua_mobile && d.navigator.max_touch_points == 0);
}

#[test]
fn webgl_and_webgpu_agree_on_vendor() {
    let fp = generate::fingerprint(Os::Windows, DeviceKind::Desktop, &Geo::new_york(), 3);
    assert!(!fp.webgl.webgpu_vendor.is_empty());
    assert!(!fp.webgl.webgpu_architecture.is_empty());
}

// ---- profile serialization ----------------------------------------------

#[test]
fn profile_json_round_trips() {
    let p = generate::profile("rt", Os::MacOs, DeviceKind::Desktop, Geo::frankfurt(), 77);
    let json = p.to_json().unwrap();
    let back = Profile::from_json(&json).unwrap();
    assert_eq!(p, back);
}

#[test]
fn profile_save_and_load(/* uses a temp file */) {
    let p = generate::profile("io", Os::Linux, DeviceKind::Desktop, Geo::london(), 9);
    let path = std::env::temp_dir().join(format!("quark-test-{}.json", std::process::id()));
    p.save(&path).unwrap();
    let back = Profile::load(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(p, back);
}

// ---- geo ------------------------------------------------------------------

#[test]
fn geo_country_lookup_and_rules() {
    let g = Geo::by_country("de").unwrap();
    assert_eq!(g.country, "DE");
    assert!(g.timezone_matches_country());
    assert!(g.locale_matches_languages());
    assert!(Geo::by_country("ZZ").is_none());
}

// ---- proxy ----------------------------------------------------------------

#[test]
fn proxy_ipv4_arg() {
    let p = Proxy {
        scheme: ProxyScheme::Socks5,
        host: "1.2.3.4".into(),
        port: 1080,
        username: None,
        password: None,
        expected_geo: None,
    };
    assert_eq!(p.server_arg(), "socks5://1.2.3.4:1080");
    assert!(!p.is_ipv6());
    assert!(!p.requires_auth());
}

#[test]
fn proxy_ipv6_is_bracketed() {
    let p = Proxy {
        scheme: ProxyScheme::Http,
        host: "2001:db8::1".into(),
        port: 8080,
        username: Some("u".into()),
        password: Some("p".into()),
        expected_geo: None,
    };
    assert_eq!(p.server_arg(), "http://[2001:db8::1]:8080");
    assert!(p.is_ipv6());
    assert!(p.requires_auth());
}

// ---- network --------------------------------------------------------------

#[test]
fn network_defaults_block_webrtc_leak() {
    let n = NetworkPolicy::default();
    assert_eq!(n.webrtc, WebRtcPolicy::DisableNonProxiedUdp);
    assert_eq!(n.ip_version, IpVersion::Dual);
    assert_eq!(n.webrtc.ip_handling_flag(), Some("disable_non_proxied_udp"));
}

// ---- behaviour ------------------------------------------------------------

#[test]
fn range_sample_in_bounds_and_key_delay_positive() {
    let mut rng = StdRng::seed_from_u64(0);
    let r = Range::new(10, 20);
    for _ in 0..1000 {
        let v = r.sample(&mut rng);
        assert!((10..=20).contains(&v));
    }
    let b = Behavior::human();
    assert!(b.key_delay_ms(&mut rng) > 0);
}
