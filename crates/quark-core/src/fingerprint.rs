//! The observable surface of a browser instance.
//!
//! These fields feed both the CDP overrides (UA, device metrics) and the stealth
//! script produced by [`crate::spoof`]. The important property: every field must
//! be *consistent* with the others — [`crate::consistency`] enforces that.

use serde::{Deserialize, Serialize};

/// The full observable fingerprint of one instance.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Fingerprint {
    pub navigator: Navigator,
    pub screen: Screen,
    pub webgl: WebGl,
    pub hardware: Hardware,
    /// Installed system fonts (a consistent surface against font enumeration).
    pub fonts: Vec<String>,
    pub canvas: NoisePolicy,
    pub audio: NoisePolicy,
}

/// The `navigator.*` and User-Agent Client Hints surface.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Navigator {
    pub user_agent: String,
    /// `navigator.platform` — e.g. "Win32", "MacIntel", "Linux x86_64", "Linux armv8l".
    pub platform: String,
    pub vendor: String,
    /// Primary language, e.g. "tr-TR".
    pub language: String,
    pub languages: Vec<String>,
    pub hardware_concurrency: u32,
    /// `navigator.deviceMemory` (GB; the discrete 0.25..8 values).
    pub device_memory: u32,
    pub max_touch_points: u32,
    pub app_version: String,
    // --- User-Agent Client Hints (Sec-CH-UA*) ---
    /// Chromium major version, e.g. "131".
    pub ua_full_version: String,
    /// "Windows" | "macOS" | "Linux" | "Android" | "iOS".
    pub ua_platform: String,
    pub ua_platform_version: String,
    /// "x86" | "arm".
    pub ua_architecture: String,
    pub ua_bitness: String,
    pub ua_mobile: bool,
    /// Device model on mobile, empty on desktop.
    pub ua_model: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub avail_width: u32,
    pub avail_height: u32,
    pub color_depth: u32,
    pub pixel_depth: u32,
    pub device_pixel_ratio: f64,
    /// Initial window inner size (viewport).
    pub inner_width: u32,
    pub inner_height: u32,
}

/// The graphics-card marking surface: `WEBGL_debug_renderer_info`, the core GL
/// strings, and the matching WebGPU adapter identity.
///
/// Chrome exposes the GPU through *three* channels that must agree — classic GL
/// `getParameter`, the `WEBGL_debug_renderer_info` extension, and WebGPU's
/// `adapter.info`. Reporting an NVIDIA card over WebGL but an Intel one over
/// WebGPU is a contradiction, so all of them are driven from the same values.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WebGl {
    /// UNMASKED_VENDOR_WEBGL, e.g. "Google Inc. (NVIDIA)".
    pub vendor: String,
    /// UNMASKED_RENDERER_WEBGL, e.g. "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 ...)".
    pub renderer: String,
    pub version: String,
    pub shading_language_version: String,
    /// WebGPU `adapter.info.vendor`, e.g. "nvidia" (lowercase, by convention).
    #[serde(default)]
    pub webgpu_vendor: String,
    /// WebGPU `adapter.info.architecture`, e.g. "ampere".
    #[serde(default)]
    pub webgpu_architecture: String,
}

/// The hardware surface — *must match* `navigator` (a consistency rule).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub cpu_cores: u32,
    pub memory_gb: u32,
    pub gpu_vendor: String,
}

/// Noise policy for trace surfaces such as canvas/audio.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NoisePolicy {
    pub mode: NoiseMode,
    /// Seed — produces the same (stable) noise within one profile.
    pub seed: u64,
}

impl NoisePolicy {
    pub fn stable(seed: u64) -> Self {
        Self {
            mode: NoiseMode::Noise,
            seed,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NoiseMode {
    /// Pass the real value through (no noise).
    Off,
    /// Add stable, seeded, session-constant small noise (recommended).
    Noise,
    /// Block entirely (return empty/zero for some APIs) — most visible, safest.
    Block,
}

impl Fingerprint {
    /// Whether this fingerprint describes a mobile device.
    pub fn is_mobile(&self) -> bool {
        self.navigator.ua_mobile
    }
}
