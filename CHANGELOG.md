# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.2] — 2026-12-02

### Changed

- **README refresh.** The release badge is green, and the docs now describe the
  green dashboard, native browser chrome, responsive viewport and toast
  notifications; the test count is updated.
- **Slimmer, themed scrollbar.** The dashboard scrollbar is now slim with a
  transparent track and a rounded green thumb that blends with the page instead
  of showing a white gutter.

## [0.3.1] — 2026-12-02

### Changed

- **Real browser chrome, no overlay.** `quark app` no longer injects a toolbar
  over every page. The dashboard is a normal tab; sites open with the browser's
  native tabs and address bar, so page content is never covered.
- **Responsive and fullscreen fixed.** Interactive desktop sessions now start
  maximized and skip fixed viewport emulation, so resizing the window and going
  fullscreen actually reflow the page. Mobile profiles keep their emulated
  viewport.
- **Cleaner dashboard** in a green palette, with **toast notifications** for
  identity changes, leak checks, traffic verification and sessions, and an
  icon-only GitHub link.

## [0.3.0] — 2026-12-02

### Changed

- **New app UI** — the dashboard and the integrated toolbar are rebuilt around a
  centered hero, generous white space, soft rounded cards and a clean nav. The
  colour system is indigo on paper (`#3034ff` primary, `#121926` ink, `#f8fafc`
  background, `#e3e8ef` borders), with light theme panels and a dark result
  console. Icons use a thin, rounded stroke style and the app icon is refreshed.
- The dashboard is now responsive, with anchored sections (Identity, Network,
  Session), a feature strip and subtle motion that respects reduced-motion.

## [0.2.3] — 2026-12-01

### Added

- **Tier 0 (engine) foundation** — the start of the patched-Chromium work,
  built locally (`build/build.sh` fetch→sync→patch→compile→package). A new
  engine module (`patches/quark/quark_profile.{h,cc}`) reads the active profile
  from `$QUARK_PROFILE` *inside* the browser so fingerprint values have no
  runtime-JS trace, plus a worked example patch and honest, milestone-pinned
  build docs. Not a finished engine — unverified until built on real hardware.
- `quark-launch` now writes the profile and sets `QUARK_PROFILE` for the browser
  process, so one patched build serves any profile (stock Chromium ignores it —
  the two tiers share one wiring).
- **Benchmark framework** (`benchmarks/`): a neutral detection probe
  (`detect.js`) that dumps every signal a bot-detector inspects, and a scorer
  (`scorecard.mjs`) to compare browsers side by side — run it against Quark,
  Camoufox, BotBrowser, Puppeteer-stealth and plain Chrome to produce a real,
  reproducible comparison (method published, not invented numbers).

### Changed

- **Anti-detection hardening**: the stealth script now also neutralises headless
  tells — `outerWidth`/`outerHeight` of `0` are mirrored to the inner viewport,
  `navigator.pdfViewerEnabled` reports `true`, and `screenY` is nudged off zero.
- **Professionalised the README** and labelled the project **alpha** up front,
  with an honest Tier-1-vs-Tier-0 comparison and a link to the benchmarks. The
  engine/core tier is named **Tier 0** (deeper = lower, like Ring 0).
- **Recoloured the app UI** to a calm monochrome ash dark theme — dropped the
  blue/violet accent gradients for neutral greys with a crisp near-white CTA.

## [0.2.2] — 2026-12-01

### Added

- **`quark install` / `quark uninstall`** — register Quark as a real desktop
  application: a `.desktop` entry + icon in the apps menu on Linux, a
  `Quark Browser.app` bundle on macOS. `install.sh` now runs it automatically.
- **Signed, checksum-verified install**: the release publishes a `.sha256` next
  to every archive, and `install.sh` downloads and **verifies the SHA-256**
  before installing (refuses on mismatch).

### Changed

- **Redesigned the app UI** — the integrated toolbar and dashboard are now
  compact and modern: inline SVG icons, a pill address bar, a slide-over settings
  panel with short explanations under each control, and clearer result readouts.
- Quark's own downloaded Chrome on Linux now launches with `--test-type`
  `--disable-infobars`, removing the yellow "unsupported flag" / automation bar
  at the top of the window.

## [0.2.1] — 2026-12-01

### Fixed

- **Auto-downloaded Chrome timed out / "waiting for the DevTools endpoint" on
  Linux.** A Quark-downloaded Chrome-for-Testing has no SUID sandbox, and modern
  Linux (Ubuntu 23.10+/24.04) blocks the unprivileged-userns sandbox, so Chrome
  died at startup. Quark now launches its *own managed* Chrome with
  `--no-sandbox --disable-dev-shm-usage` on Linux (a system-installed browser is
  still launched sandboxed). The CDP connect timeout is raised to 30 s with a
  fallback to the port Chrome records in `DevToolsActivePort`.
- The browser's stderr is captured; on a startup failure Quark now reports the
  real cause (blocked sandbox, a missing shared library with the `apt-get`
  line to fix it, early exit) instead of a bare timeout.

## [0.2.0] — 2026-12-01

### Added

- **Standalone app — `quark app` (the default with no arguments)**: opens a
  hardened Quark browser with an **integrated toolbar** injected into every page
  (shadow-DOM, English) and a dashboard home page, backed by a small local
  control server. From the toolbar/dashboard you browse (URL bar), swap identity
  (OS/device/country/seed), toggle WebRTC and IP-stack, run **leak** and
  **traffic-verify** checks, and save/load the session — no terminal needed.
  Running `quark` with no subcommand starts this, so the release binary opens a
  browser on double-click. Double-click launchers are bundled per platform.
- **Automatic browser download**: when no Chromium-family browser is installed,
  Quark downloads a pinned Chrome-for-Testing into `~/.quark-browsers` (override
  with `$QUARK_BROWSERS_DIR`) and uses it — so "download Quark and run" just
  works. The CLI enables this; `LaunchOptions::auto_download` controls it for
  libraries. Verified end to end against a fresh cache.
- `LaunchedBrowser::{add_init_script, reapply_identity, is_running,
  wait_for_exit}` supporting the app shell.

### Fixed

- The app shell starts its control server *before* navigating to the dashboard,
  so the first page always loads.

## [0.1.3] — 2026-12-01

### Added

- **Fake camera & microphone** (`quark-core::media`): synthesize a capture
  device so `getUserMedia` always succeeds (auto-granted), optionally feeding a
  file into the camera/mic. `write_test_y4m` generates a lifelike moving clip.
  CLI: `quark launch --fake-media | --fake-video <f> | --fake-audio <f> |
  --make-camera <f>`. The stealth script relabels tracks so a synthesized device
  never reads as `Fake Default Audio Input` or leaks the backing file path —
  labels look like a real `Integrated Camera` / `Microphone (Realtek(R) Audio)`.
- **Traffic & playback verification** (`quark-core::trace`): read the browser's
  Performance timeline to prove a navigation produced real traffic — TLS
  handshake, HTTP status, negotiated protocol (h2/h3) and bytes — and
  `probe_playback` proves a `<video>`/`<audio>` genuinely advanced (the far side
  really served it). CLI: `quark verify <url> [--playback video] [--json]`.
- **iOS / mobile touch gestures** (`quark-core::touch`): humanized
  tap / double-tap / long-press / swipe / fling with iOS-flavoured timing, eased
  and slightly curved. CLI: `quark gesture --kind swipe|fling|tap|...`.
- **Proxy URL parsing** (`Proxy::parse`): accepts
  `scheme://[user:pass@]host:port`, bare `host:port`, IPv6 (bracketed or bare),
  percent-encoded credentials, scheme/port defaults. CLI `--proxy <url>` and
  `--expected-country <CC>` on `generate`/`launch`/`verify`, plus a new
  **`quark proxy <url>`** that launches through the proxy and reports the real
  exit IPv4/IPv6, dual-stack warning and expected timezone.

### Fixed

- **First-page stealth gap**: the browser now launches to `about:blank` and
  navigates to the start URL only after the stealth init-script is registered, so
  the *first* page no longer loads before the spoof is in place.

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
