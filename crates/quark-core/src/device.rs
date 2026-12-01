//! Device classes and operating systems.
//!
//! For realism, fingerprints are not invented at random; they are drawn from
//! pools of real device families. These types are used by [`crate::generate`] to
//! weave a consistent [`crate::Fingerprint`].

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    Desktop,
    Mobile,
    Tablet,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Windows,
    #[serde(rename = "macos")]
    MacOs,
    Linux,
    Android,
    #[serde(rename = "ios")]
    Ios,
}

impl Os {
    /// The `navigator.platform` value.
    pub fn navigator_platform(&self, arch_arm: bool) -> &'static str {
        match self {
            Os::Windows => "Win32",
            Os::MacOs => "MacIntel",
            Os::Linux => {
                if arch_arm {
                    "Linux armv8l"
                } else {
                    "Linux x86_64"
                }
            }
            Os::Android => "Linux armv8l",
            Os::Ios => "iPhone",
        }
    }

    /// The Sec-CH-UA-Platform value.
    pub fn ua_platform(&self) -> &'static str {
        match self {
            Os::Windows => "Windows",
            Os::MacOs => "macOS",
            Os::Linux => "Linux",
            Os::Android => "Android",
            Os::Ios => "iOS",
        }
    }

    pub fn is_mobile(&self) -> bool {
        matches!(self, Os::Android | Os::Ios)
    }
}

/// `(width, height, devicePixelRatio)` screen pool, by OS.
pub fn screen_pool(os: Os) -> &'static [(u32, u32, f64)] {
    match os {
        Os::Windows | Os::Linux => &[
            (1920, 1080, 1.0),
            (2560, 1440, 1.0),
            (1536, 864, 1.25),
            (1366, 768, 1.0),
            (3840, 2160, 1.5),
        ],
        Os::MacOs => &[(1512, 982, 2.0), (1728, 1117, 2.0), (2560, 1440, 2.0)],
        Os::Android => &[(412, 915, 2.625), (393, 873, 2.75), (360, 800, 3.0)],
        Os::Ios => &[(390, 844, 3.0), (430, 932, 3.0), (375, 812, 3.0)],
    }
}

/// `(UNMASKED_VENDOR, UNMASKED_RENDERER, gpu_vendor)` WebGL pool, by OS.
pub fn webgl_pool(os: Os) -> &'static [(&'static str, &'static str, &'static str)] {
    match os {
        Os::Windows | Os::Linux => &[
            (
                "Google Inc. (NVIDIA)",
                "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11 vs_5_0 ps_5_0, D3D11)",
                "NVIDIA Corporation",
            ),
            (
                "Google Inc. (Intel)",
                "ANGLE (Intel, Intel(R) UHD Graphics 630 Direct3D11 vs_5_0 ps_5_0, D3D11)",
                "Intel Inc.",
            ),
            (
                "Google Inc. (AMD)",
                "ANGLE (AMD, AMD Radeon RX 6600 Direct3D11 vs_5_0 ps_5_0, D3D11)",
                "ATI Technologies Inc.",
            ),
        ],
        Os::MacOs => &[(
            "Google Inc. (Apple)",
            "ANGLE (Apple, ANGLE Metal Renderer: Apple M2, Unspecified Version)",
            "Apple Inc.",
        )],
        Os::Android => &[
            (
                "Google Inc. (Qualcomm)",
                "ANGLE (Qualcomm, Adreno (TM) 730, OpenGL ES 3.2)",
                "Qualcomm",
            ),
            (
                "Google Inc. (ARM)",
                "ANGLE (ARM, Mali-G78 MP14, OpenGL ES 3.2)",
                "ARM",
            ),
        ],
        Os::Ios => &[("Apple Inc.", "Apple GPU", "Apple Inc.")],
    }
}

/// A typical font set per OS (a consistent surface against font enumeration).
pub fn font_pool(os: Os) -> Vec<String> {
    let s = |x: &str| x.to_string();
    match os {
        Os::Windows => vec![
            s("Arial"),
            s("Calibri"),
            s("Cambria"),
            s("Consolas"),
            s("Courier New"),
            s("Georgia"),
            s("Segoe UI"),
            s("Tahoma"),
            s("Times New Roman"),
            s("Verdana"),
        ],
        Os::MacOs => vec![
            s("Arial"),
            s("Avenir"),
            s("Georgia"),
            s("Helvetica"),
            s("Helvetica Neue"),
            s("Menlo"),
            s("Monaco"),
            s("San Francisco"),
            s("Times New Roman"),
        ],
        Os::Linux => vec![
            s("DejaVu Sans"),
            s("DejaVu Serif"),
            s("Liberation Sans"),
            s("Liberation Serif"),
            s("Noto Sans"),
            s("Ubuntu"),
            s("Cantarell"),
        ],
        Os::Android => vec![
            s("Roboto"),
            s("Noto Sans"),
            s("Noto Serif"),
            s("Droid Sans"),
        ],
        Os::Ios => vec![
            s("San Francisco"),
            s("Helvetica Neue"),
            s("Georgia"),
            s("Times New Roman"),
        ],
    }
}

/// A plausible discrete `deviceMemory` pool for the OS.
pub fn memory_pool(os: Os) -> &'static [u32] {
    match os {
        Os::Windows | Os::Linux | Os::MacOs => &[8, 16, 32],
        Os::Android | Os::Ios => &[4, 6, 8],
    }
}

/// `hardwareConcurrency` pool.
pub fn cores_pool(os: Os) -> &'static [u32] {
    match os {
        Os::Windows | Os::Linux | Os::MacOs => &[4, 8, 12, 16],
        Os::Android | Os::Ios => &[6, 8],
    }
}
