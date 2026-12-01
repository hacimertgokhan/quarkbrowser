# Fingerprinting model

A **Profile** is the whole identity. This document describes each surface and the consistency
rules that bind them.

## The profile

```jsonc
{
  "name": "us-desktop",
  "seed": 42,
  "fingerprint": { "navigator": …, "screen": …, "webgl": …, "hardware": …, "fonts": […], "canvas": …, "audio": … },
  "geo":        { "timezone": …, "locale": …, "languages": […], "latitude": …, "longitude": …, "accuracy": …, "country": … },
  "proxy":      { "scheme": …, "host": …, "port": …, "expectedGeo": … },   // optional
  "behavior":   { "typingWpm": …, "keyJitterMs": …, "mouseSpeedPxS": …, "mouseOvershoot": …, … },
  "network":    { "webrtc": …, "ipVersion": …, "throttle": …, "rateLimit": …, "blockResourceTypes": […], "offline": false },
  "security":   { "isolateProfile": true, "disableTelemetry": true, "stripAutomationFlags": true, … },
  "startUrl":   null
}
```

## Surfaces

### navigator & Client Hints
`userAgent`, `platform`, `vendor`, `language`/`languages`, `hardwareConcurrency`, `deviceMemory`,
`maxTouchPoints`, plus the full `Sec-CH-UA*` set (`uaPlatform`, `uaPlatformVersion`,
`uaArchitecture`, `uaBitness`, `uaMobile`, `uaModel`, `uaFullVersion`). The launcher applies these
both as flags and via CDP `Network.setUserAgentOverride` with full `userAgentMetadata`, so the UA
string and the Client-Hints object agree.

### screen
`width`/`height`, `availWidth`/`availHeight`, `colorDepth`/`pixelDepth`, `devicePixelRatio`, and
the initial `inner*` viewport. Applied via CDP `Emulation.setDeviceMetricsOverride`.

### WebGL / WebGPU (the graphics-card marking)
Chrome exposes the GPU through **three** channels that must agree:
1. classic GL `getParameter` (`UNMASKED_VENDOR_WEBGL` = 37445, `UNMASKED_RENDERER_WEBGL` = 37446),
2. the `WEBGL_debug_renderer_info` extension (must advertise itself in `getSupportedExtensions`),
3. WebGPU `adapter.info` (`vendor`, `architecture`).

The stealth script drives all three from the same card, so reporting an NVIDIA GPU over WebGL but
an Intel one over WebGPU can't happen.

### hardware
`cpuCores`, `memoryGb`, `gpuVendor` — mirror `navigator.hardwareConcurrency` / `deviceMemory`, and
the consistency checker enforces the match.

### canvas & audio noise
A seeded, **stable** per-profile perturbation (`off` / `noise` / `block`). Stable noise means the
same profile produces the same canvas hash every time — randomising per call is itself a signal.

## Consistency

`quark-core::consistency` is the heart of anti-detect. It flags, among others:

| Rule | Severity |
|---|---|
| `hardwareConcurrency` ≠ `hardware.cpuCores` | error |
| `deviceMemory` ≠ `hardware.memoryGb` | error |
| UA says "Mobile" but `uaMobile` is false (or vice-versa) | error |
| mobile with `maxTouchPoints == 0` | error |
| Apple GPU on a non-Apple OS | error |
| `navigator.language` ≠ `geo.locale` | error |
| timezone inconsistent with country | error |
| **proxy `expectedGeo` timezone/country ≠ profile geo** (IP/timezone contradiction) | error |
| desktop with touch points; UA Chrome version ≠ `uaFullVersion`; language ordering | warn |

`quark validate <profile>` returns a non-zero exit code on any **error**, so profiles can be
gated in CI.

## Reproducibility

`generate::profile(name, os, kind, geo, seed)` is deterministic: the same inputs yield the same
profile, byte for byte. That's how an account keeps a **stable** fingerprint across sessions —
store the seed, regenerate the identity. Change the seed for a new, still-consistent identity.
