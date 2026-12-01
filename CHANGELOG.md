# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] — 2026-12-01

### Added

- **Humanized typing** (`quark-core::typing`): real keystroke sequences with
  adjacent-key typos, backspace corrections and thinking pauses; `quark type`.
- **camoufox/botbrowser-parity spoof surfaces** in the stealth script:
  `navigator.plugins`/`mimeTypes` (PDF viewer set), Battery API,
  `navigator.connection`, `mediaDevices.enumerateDevices`, speech-synthesis
  voices, `screen.orientation`, and a richer `window.chrome`.
- **A/B test** (`quark-launch::tests::ab`): vanilla browser vs Quark, proving the
  fingerprint changes (platform/UA/cores/WebGL) and that "HeadlessChrome" is hidden.
- `quark completions` (bash/zsh/fish/powershell/elvish).
- **Prebuilt binaries**: a release workflow builds Linux/macOS/Windows archives
  and attaches them to the GitHub release; `install.sh` one-liner installer.
- Project logo and README header.

### Changed

- `quark launch` warns when run headless (headful is less detectable and the
  recommended default).

## [0.1.0] — 2026-12-01

The first alpha. Tier 1 (runtime injection) foundation.

### Added

- **quark-core**: fingerprint model (navigator + Client Hints, screen, WebGL/WebGPU, hardware,
  fonts, canvas/audio noise); device presets (desktop/mobile/tablet across Windows/macOS/Linux/
  Android/iOS); seeded, reproducible, internally-consistent generation.
- **Consistency checker**: catches CPU/memory, UA/platform, GPU/OS, language/geo and
  **timezone↔IP (proxy)** contradictions.
- **Geo** model with timezone/country/locale coherence.
- **Proxy** support (http/https/socks5), IPv4 and IPv6 (literal bracketing), with expected-geo.
- **Humanized behaviour** model and a **motion engine** (Bézier mouse paths with overshoot, scroll
  sequences, click and dwell timings).
- **Network policy**: WebRTC leak protection, IP-version preference, bandwidth throttling,
  per-domain rate limiting, resource-type blocking, offline mode.
- **Leak auditing**: static audit (WebRTC/dual-stack/timezone-IP) and live IPv4/IPv6 detection.
- **ProfileBuilder**: fluent, ergonomic profile construction for automation.
- **quark-cdp**: a minimal synchronous Chrome DevTools Protocol client.
- **quark-launch**: browser discovery, hardened + de-Googled launch flags (automation-signal
  stripping, Google-integration silencing), CDP overrides (UA/Client-Hints, device metrics,
  timezone, locale, geolocation, touch, throttling, stealth-script injection), and runtime controls
  (navigate, evaluate, cookies, offline, URL blocking, geolocation, screenshots).
- **quark-cli** (`quark`): `doctor`, `generate`, `validate`, `checkup`, `show`, `launch`,
  `leak-check`, `bridge` (Meridian endpoint), `screenshot`, `motion`.
- Meridian integration docs and the CDP bridge endpoint.
- Tests across all crates, a live end-to-end browser test, and criterion benchmarks.

### Notes

- This is Tier 1: effective against common and mid-tier detectors. Engine-level patches (Tier 2)
  are scaffolded under `patches/` and `build/`.
- Proxy authentication (user/pass) is not yet implemented; unauthenticated/IP-allowlisted proxies
  work today.

[Unreleased]: https://github.com/hacimertgokhan/quarkbrowser/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/hacimertgokhan/quarkbrowser/releases/tag/v0.1.0
