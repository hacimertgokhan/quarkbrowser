//! Seeded, reproducible and *internally consistent* profile generation.
//!
//! The same `(os, kind, geo, seed)` always yields the same profile — this is how
//! an account's fingerprint can stay **stable** across sessions. Changing the
//! seed produces a new but still consistent identity.

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

use crate::device::{self, DeviceKind, Os};
use crate::fingerprint::{Fingerprint, Hardware, Navigator, NoisePolicy, Screen, WebGl};
use crate::geo::Geo;
use crate::network::NetworkPolicy;
use crate::profile::{LaunchSecurity, Profile};

/// The Chromium major-version pool used for generation (recent stable slice).
const CHROME_MAJORS: &[u32] = &[129, 130, 131, 132];

const ANDROID_MODELS: &[&str] = &["Pixel 7", "Pixel 8", "SM-S918B", "SM-A546B", "2211133G"];
const IOS_MODELS: &[&str] = &["iPhone14,3", "iPhone15,2", "iPhone16,1"];

fn pick<'a, T>(rng: &mut StdRng, items: &'a [T]) -> &'a T {
    items.choose(rng).expect("pool must not be empty")
}

/// Weave a consistent fingerprint from the given axes.
pub fn fingerprint(os: Os, kind: DeviceKind, geo: &Geo, seed: u64) -> Fingerprint {
    let mut rng = StdRng::seed_from_u64(seed);

    let major = *pick(&mut rng, CHROME_MAJORS);
    let arm = os.is_mobile();
    let mobile = matches!(kind, DeviceKind::Mobile);

    let (sw, sh, dpr) = *pick(&mut rng, device::screen_pool(os));
    let (gl_vendor, gl_renderer, gpu_vendor) = *pick(&mut rng, device::webgl_pool(os));
    let cores = *pick(&mut rng, device::cores_pool(os));
    let memory = *pick(&mut rng, device::memory_pool(os));

    let model = match os {
        Os::Android => pick(&mut rng, ANDROID_MODELS).to_string(),
        Os::Ios => pick(&mut rng, IOS_MODELS).to_string(),
        _ => String::new(),
    };

    let user_agent = build_ua(os, major, &model, mobile);
    let ua_platform_version = match os {
        Os::Windows => "15.0.0",
        Os::MacOs => "14.5.0",
        Os::Linux => "",
        Os::Android => "14.0.0",
        Os::Ios => "17.5.0",
    }
    .to_string();

    // Viewport sits a little below the screen — browser chrome / bars.
    let inner_h = sh.saturating_sub(if mobile { 90 } else { 139 });

    let navigator = Navigator {
        user_agent,
        platform: os.navigator_platform(arm).to_string(),
        vendor: "Google Inc.".to_string(),
        language: geo.locale.clone(),
        languages: geo.languages.clone(),
        hardware_concurrency: cores,
        device_memory: memory,
        max_touch_points: if os.is_mobile() || matches!(kind, DeviceKind::Tablet) {
            5
        } else {
            0
        },
        app_version: format!("5.0 ({})", ua_platform_short(os)),
        ua_full_version: major.to_string(),
        ua_platform: os.ua_platform().to_string(),
        ua_platform_version,
        ua_architecture: if arm { "arm".into() } else { "x86".into() },
        ua_bitness: "64".into(),
        ua_mobile: mobile,
        ua_model: model,
    };

    let screen = Screen {
        width: sw,
        height: sh,
        avail_width: sw,
        avail_height: if mobile { sh } else { sh.saturating_sub(40) },
        color_depth: 24,
        pixel_depth: 24,
        device_pixel_ratio: dpr,
        inner_width: sw,
        inner_height: inner_h,
    };

    let (webgpu_vendor, webgpu_arch) = webgpu_identity(gpu_vendor);
    let webgl = WebGl {
        vendor: gl_vendor.to_string(),
        renderer: gl_renderer.to_string(),
        version: "WebGL 1.0 (OpenGL ES 2.0 Chromium)".into(),
        shading_language_version: "WebGL GLSL ES 1.0 (OpenGL ES GLSL ES 1.0 Chromium)".into(),
        webgpu_vendor: webgpu_vendor.into(),
        webgpu_architecture: webgpu_arch.into(),
    };

    let hardware = Hardware {
        cpu_cores: cores,
        memory_gb: memory,
        gpu_vendor: gpu_vendor.to_string(),
    };

    // Noise seeds are derived from the profile seed too -> stable yet unique.
    let canvas = NoisePolicy::stable(rng.gen::<u64>());
    let audio = NoisePolicy::stable(rng.gen::<u64>());

    Fingerprint {
        navigator,
        screen,
        webgl,
        hardware,
        fonts: device::font_pool(os),
        canvas,
        audio,
    }
}

/// Weave a full profile (default security + network policy, no proxy).
pub fn profile(name: &str, os: Os, kind: DeviceKind, geo: Geo, seed: u64) -> Profile {
    let fp = fingerprint(os, kind, &geo, seed);
    Profile {
        name: name.to_string(),
        seed,
        fingerprint: fp,
        geo,
        proxy: None,
        behavior: Default::default(),
        network: NetworkPolicy::default(),
        media: Default::default(),
        security: LaunchSecurity::default(),
        start_url: None,
    }
}

/// Map a WebGL GPU vendor to the matching WebGPU `(vendor, architecture)` so the
/// GL and WebGPU channels report the same card.
fn webgpu_identity(gpu_vendor: &str) -> (&'static str, &'static str) {
    let v = gpu_vendor.to_ascii_lowercase();
    if v.contains("nvidia") {
        ("nvidia", "ampere")
    } else if v.contains("intel") {
        ("intel", "gen-12lp")
    } else if v.contains("ati") || v.contains("amd") || v.contains("radeon") {
        ("amd", "rdna2")
    } else if v.contains("apple") {
        ("apple", "apple-m")
    } else if v.contains("qualcomm") {
        ("qualcomm", "adreno-7xx")
    } else if v.contains("arm") {
        ("arm", "mali-valhall")
    } else {
        ("unknown", "unknown")
    }
}

fn ua_platform_short(os: Os) -> &'static str {
    match os {
        Os::Windows => "Windows NT 10.0; Win64; x64",
        Os::MacOs => "Macintosh; Intel Mac OS X 10_15_7",
        Os::Linux => "X11; Linux x86_64",
        Os::Android => "Linux; Android 14",
        Os::Ios => "iPhone; CPU iPhone OS 17_5 like Mac OS X",
    }
}

fn build_ua(os: Os, major: u32, model: &str, mobile: bool) -> String {
    let wk = "AppleWebKit/537.36 (KHTML, like Gecko)";
    match os {
        Os::Windows => format!(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) {wk} Chrome/{major}.0.0.0 Safari/537.36"
        ),
        Os::MacOs => format!(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) {wk} Chrome/{major}.0.0.0 Safari/537.36"
        ),
        Os::Linux => format!(
            "Mozilla/5.0 (X11; Linux x86_64) {wk} Chrome/{major}.0.0.0 Safari/537.36"
        ),
        Os::Android => {
            // Chrome only puts "Mobile" in the UA on phones, not on tablets.
            let m = if mobile { "Mobile " } else { "" };
            format!(
                "Mozilla/5.0 (Linux; Android 14; {model}) {wk} Chrome/{major}.0.0.0 {m}Safari/537.36"
            )
        }
        Os::Ios => {
            let m = if mobile { "Mobile/15E148 " } else { "" };
            format!(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) {wk} CriOS/{major}.0.0.0 {m}Safari/604.1"
            )
        }
    }
}
