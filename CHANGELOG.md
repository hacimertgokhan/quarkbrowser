# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.2] — 2026-12-01

### Added

- **Durable sessions** (`quark-core::session`): a `CookieJar` that captures and
  restores cookies losslessly — Secure / HttpOnly / SameSite, the
  `__Secure-`/`__Host-` prefix rules and CHIPS partition keys all preserved — so a
  Google (or any) login survives a full restart. It recognises the login-anchor
  cookies (`SID`, `__Secure-1PSID`, the rotating `__Secure-1PSIDTS`, …), re-saves
  the rotating refresh tokens every run, and reports whether a jar still holds a
  live login.
- **Stable device identity** (`session::device_digest`): a seed-stable fingerprint
  of the device-defining fields (UA, platform, CPU/RAM, screen+DPR, GPU, timezone,
  locale). Sessions are stamped with it so reusing the same seed is seen as **one
  device across restarts** — not a new device to re-challenge. A jar restored under
  a different identity is flagged.
- `quark launch --persist <name>` (durable, reusable profile directory) and
  `--session <file>` (restore the login on launch, save it back on exit).
- `quark session <jar>` — inspect a saved session (cookie counts, Google login
  status, device stamp; `--profile` checks the device match).
- `LaunchOptions::persistent(name)`, `LaunchedBrowser::{export_cookies,
  import_cookies, save_session, load_session}`, `persistent_user_data_dir`.
- **A live session test** (`quark-launch::tests::session`): plants a login,
  restarts, and proves the cookies return under the same device identity.

### Fixed

- A persistent user-data directory is no longer deleted on exit, so logins,
  local storage and IndexedDB survive restarts.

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
