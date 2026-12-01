<div align="center">

<img src="docs/assets/banner.png" alt="Quark Browser" width="820">

<p>
<a href="https://github.com/hacimertgokhan/quarkbrowser/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/hacimertgokhan/quarkbrowser/actions/workflows/ci.yml/badge.svg"></a>
<a href="https://github.com/hacimertgokhan/quarkbrowser/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/hacimertgokhan/quarkbrowser?color=7b61ff"></a>
<a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
<img alt="Engine: Rust" src="https://img.shields.io/badge/engine-Rust-b7410e.svg">
<img alt="unsafe: forbidden" src="https://img.shields.io/badge/unsafe-forbidden-success.svg">
</p>

**A high-performance, low-footprint anti-detect browser framework — written in Rust.**

Consistent, configurable fingerprints sites can't tell from a real device · timezone matched to the exit IP ·
humanized mouse **and** keyboard · durable sessions that stay logged in as one device · proxy/VPN with leak detection ·
drive it with [Meridian](https://github.com/hacimertgokhan/meridian).

[Install](#install) · [Quick start](#quick-start) · [Features](#features) · [Library](#use-it-from-code) · [CLI](#cli-reference) · [Docs](docs/README.md) · [Roadmap](docs/roadmap.md)

<br>

<img src="docs/assets/motion.gif" alt="Humanized mouse path from Quark's motion engine" width="600">

<sub>A real path from Quark's motion engine — Bézier bow, variable speed, overshoot-and-correct. Made with <code>quark motion</code>.</sub>

</div>

---

## Why Quark

Modern fingerprinting doesn't look at one value — it looks for **contradictions**. A browser that claims to be
mobile but has no touch points, carries a Windows user-agent but reports an Apple GPU, announces the Istanbul
timezone while leaving through a German IP, or quietly says `HeadlessChrome` is flagged instantly, no matter how
clever its canvas noise is.

Quark treats a browser identity as **one coherent model** — navigator, screen, WebGL/WebGPU, hardware, fonts,
plugins, timezone, locale, geolocation and proxy — and refuses to let the pieces contradict each other. The identity
is pure, memory-safe Rust: fast, reproducible from a seed, and serialisable to a single JSON profile you can store,
share and version.

## Install

### Direct download (prebuilt binaries)

One line — downloads the right binary from the latest release and installs `quark`:

```bash
curl -fsSL https://raw.githubusercontent.com/hacimertgokhan/quarkbrowser/main/install.sh | sh
```

Or grab an archive yourself from the [**latest release**](https://github.com/hacimertgokhan/quarkbrowser/releases/latest):
Linux (`x86_64`), macOS (`aarch64` / `x86_64`), Windows (`x86_64`). Unpack and put `quark` on your `PATH`.

### With Cargo

```bash
cargo install --git https://github.com/hacimertgokhan/quarkbrowser quark-cli
```

### From source

```bash
git clone https://github.com/hacimertgokhan/quarkbrowser && cd quarkbrowser
cargo build --release    # binary at target/release/quark
```

> Quark drives a Chromium-family browser you already have (Chrome, Chromium, Brave, Edge). Run `quark doctor` to
> check. It doesn't ship an engine — see the [Tier 2 roadmap](docs/roadmap.md) for the patched-engine build.

## Quick start

```bash
quark doctor                                              # is a browser installed?
quark generate --os windows --device desktop --country US --seed 42 -o my.json
quark show my.json                                        # human summary
quark validate my.json                                    # consistency gate (exits non-zero on error)
quark checkup my.json                                     # leak audit (WebRTC / dual-stack / timezone-IP)

quark launch --profile my.json --url https://abrahamjuliot.github.io/creepjs/   # headful by default
quark launch --profile my.json --persist work --session work.json --url https://mail.google.com  # stay logged in
quark session work.json --profile my.json                 # inspect the saved login + device match
quark leak-check --profile my.json                        # read the REAL public IPv4/IPv6
quark bridge  --profile my.json                           # print a CDP endpoint for Meridian
```

> **Run headful.** A visible window is far less detectable than headless; headless is a giveaway. Quark is headful by
> default and warns if you ask for `--headless` (keep that for screenshots/CI).

## See it lie

The screenshot below was taken **on a Linux host** by `quark screenshot`. The page reads whatever the browser reports —
and Quark has it convinced it's a German Windows desktop with an NVIDIA RTX 3060, with `navigator.webdriver` neutralised
and `HeadlessChrome` hidden:

<div align="center">
<img src="docs/assets/fingerprint-windows-de.png" alt="Quark presenting a Windows/German fingerprint on a Linux host" width="720">
</div>

Same page, same machine, as a Turkish Android phone and a US Mac — one tool, three consistent identities:

<div align="center">
<img src="docs/assets/fingerprint-android-tr.png" alt="Android/Turkish fingerprint" width="290">
&nbsp;&nbsp;
<img src="docs/assets/fingerprint-macos-us.png" alt="macOS/US fingerprint" width="290">
</div>

<sub>Every image here was generated by Quark itself (<code>quark screenshot</code>, <code>quark motion</code>) — nothing is mocked up.</sub>

## Features

#### Fingerprint — one coherent, seeded identity
Drives `navigator` + `userAgentData` (Client Hints), screen/DPR, WebGL `UNMASKED_*`, the **WebGPU adapter**, hardware,
fonts, `plugins`/`mimeTypes`, Battery, `connection`, `mediaDevices`, speech voices and `screen.orientation` — all from
one seed, so an identity stays **stable across sessions** or rotates deterministically. Desktop / mobile / tablet across
Windows, macOS, Linux, Android, iOS.

#### Consistency checker — the anti-detect core
Rejects profiles that contradict themselves: CPU/memory vs `navigator`, UA vs platform, GPU vs OS, language vs geo, and
**timezone vs the proxy exit IP**. `quark validate` fails CI on any error.

#### Leak detection — static **and** live
`quark checkup` audits a profile for WebRTC leaks, the **dual-stack IPv4/IPv6** trap, and timezone/IP mismatches.
`quark leak-check` launches the browser and reads the *actual* public IPv4 and IPv6 it exits from.

#### Proxy / VPN
http / https / socks5, IPv4 **and** IPv6 (literals auto-bracketed), with expected-geo so the timezone/IP rule can be
enforced. WebRTC local-IP leak protection on by default.

#### Humanized behaviour — mouse **and** keyboard
A motion engine produces realistic mouse paths (Bézier + overshoot + tremor), scrolling, clicks and dwell timings — and
a **typing engine** that makes adjacent-key typos, backspaces and retypes, with thinking pauses. Concrete event
sequences for an automation layer to replay.

#### Durable sessions — stay logged in, as one device
Captures and restores cookies **losslessly** — Secure / HttpOnly / SameSite, the `__Secure-`/`__Host-` prefix rules and
CHIPS partition keys all intact — so a Google (or any) login survives a full restart. It understands the login-anchor
cookies (`SID`, `__Secure-1PSID`, the rotating `__Secure-1PSIDTS` refresh token, …) and re-saves the rotating ones every
run. Each profile seed carries a **stable device identity**, and sessions are stamped with it: reuse the same seed and
the site sees **one device across restarts**, not a new one to re-challenge.

<div align="center">
<img src="docs/assets/session-persistence.png" alt="A Google login restored after a full browser restart, under the same device identity" width="760">
</div>

<sub>Real output: a login saved in run #1 is restored in run #2 with the same device digest — verified live against Chrome 158 in <code>tests/session.rs</code>.</sub>

#### Launch hardening & de-Googling
Strips automation signals (`AutomationControlled`, `navigator.webdriver`, `HeadlessChrome`) and silences Chrome's
background Google integrations (variations, UMA, Safe-Browsing reporting, translate, optimization guide, domain
reliability, crash reporting, …).

#### Network policy & runtime controls
Bandwidth throttling, per-domain rate limiting, resource-type blocking, offline mode — plus live controls on a running
browser (navigate, evaluate, cookies get/set/clear, geolocation, URL blocking, screenshots).

#### Automation-ready
Launches with a CDP endpoint and hands it to [Meridian](docs/meridian.md) for screen-native, DOM-free driving with real
input.

## Use it from code

```rust
use quark_core::{ProfileBuilder, Os, DeviceKind, WebRtcPolicy, IpVersion};
use quark_core::behavior::Behavior;
use quark_launch::{LaunchedBrowser, LaunchOptions};

// Build a consistent identity — WebRTC and IP-stack are one line each.
let profile = ProfileBuilder::new(Os::Windows, DeviceKind::Desktop)
    .country("DE")
    .webrtc(WebRtcPolicy::DisableNonProxiedUdp)
    .ip_version(IpVersion::V4)                  // avoid the dual-stack leak
    .behavior(Behavior::fast_human())
    .build();

// Launch headful and drive it.
let mut b = LaunchedBrowser::launch(&profile, &LaunchOptions::default())?;
b.navigate("https://example.com")?;
let ips = b.detect_public_ips()?;               // live leak check
# Ok::<(), Box<dyn std::error::Error>>(())
```

```rust
// Stay logged in across restarts — one durable, same-device profile.
use quark_core::generate;
use quark_core::device::{DeviceKind, Os};
use quark_core::geo::Geo;
use quark_launch::{LaunchedBrowser, LaunchOptions};
use std::path::Path;

let profile = generate::profile("work", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 42);
let opts = LaunchOptions::persistent("work");         // stable user-data dir, kept between runs
let jar = Path::new("work.json");

let mut b = LaunchedBrowser::launch(&profile, &opts)?;
b.load_session(jar)?;                                 // restore the login (if any)
b.navigate("https://mail.google.com")?;
// ... use the browser ...
b.save_session(jar)?;                                 // persist rotated cookies, stamped with this device
# Ok::<(), Box<dyn std::error::Error>>(())
```

```rust
// Humanized input, ready for an automation layer to replay.
use quark_core::{behavior::Behavior, motion::{self, Point}, typing};
let b = Behavior::human();
let path   = motion::mouse_path_seeded(Point::new(0.0,0.0), Point::new(640.0,360.0), &b, 7);
let typed  = typing::type_text_seeded("hello world", &b, 7);   // includes typos + corrections
```

## CLI reference

| Command | What it does |
|---|---|
| `quark doctor` | Check platform + find a Chromium-family browser |
| `quark generate` | Generate a consistent profile (`--os --device --country --seed --webrtc --ip-version`) |
| `quark validate <p>` | Consistency gate (non-zero exit on error) |
| `quark checkup <p>` | Static leak audit (WebRTC / dual-stack / timezone-IP) |
| `quark show <p>` | Human-readable summary |
| `quark launch` | Launch a hardened, headful browser (`--persist <name>` keeps the profile, `--session <file>` restores/saves the login) |
| `quark session <jar>` | Inspect a saved session (cookies, Google login, device stamp; `--profile` checks the device match) |
| `quark leak-check` | Launch headless and report the real public IPv4/IPv6 |
| `quark bridge` | Launch and print a CDP endpoint (JSON) for Meridian |
| `quark screenshot <url>` | Capture a PNG through a profile |
| `quark motion` | Print a humanized mouse path (JSON) |
| `quark type <text>` | Print a humanized keystroke sequence with typos (JSON) |
| `quark completions <shell>` | Shell completions (bash/zsh/fish/powershell/elvish) |

## Workspace

| Crate | Responsibility |
|---|---|
| [`quark-core`](crates/quark-core) | Fingerprint model, generation, **consistency**, geo, proxy, behaviour, **motion**, **typing**, network, **leak audit**, **durable sessions** (cookie jar + device identity), `ProfileBuilder`, stealth-script generation. No I/O. |
| [`quark-cdp`](crates/quark-cdp) | Minimal synchronous Chrome DevTools Protocol client. |
| [`quark-launch`](crates/quark-launch) | Browser discovery, hardened + de-Googled launch, CDP overrides, runtime controls. |
| [`quark-cli`](crates/quark-cli) | The `quark` binary. |

All crates are `#![forbid(unsafe_code)]`. See [architecture](docs/architecture.md) for the honest two-tier design
(runtime injection now, engine patching scaffolded under [`patches/`](patches) and [`build/`](build)).

## Tested, end to end

- **46 unit + integration tests** across every crate — generation determinism, the consistency checker catching real
  contradictions, leak auditing, IPv6 bracketing, humanized typing (result matches the target despite typos), lossless
  cookie round-trips (Secure/`__Secure-` prefix preserved), device-identity stability, builder, arg building, CDP discovery.
- **A live end-to-end test** launches real Chrome and asserts, from inside the page, that `webdriver` is `false`, the
  platform is `Win32`, and the cores/UA/WebGL vendor are all spoofed.
- **A live session test** plants a Google-style login, restarts the browser, and proves the cookies come back under the
  **same device identity** (a different seed is correctly rejected as a different device).
- **An A/B test** (vanilla browser vs Quark) proves the fingerprint genuinely changes (Linux→Win32, 32→12 cores,
  different WebGL vendor) and that `HeadlessChrome` is hidden.
- **Benchmarks** (`cargo bench`) — every hot path is sub-millisecond:

  | Operation | Time |
  |---|---|
  | Generate a full identity | ~0.46 µs |
  | Validate consistency | ~0.06 µs |
  | Render the stealth script | ~3.3 µs |
  | Generate a humanized mouse path | ~2.9 µs |

```bash
cargo test                                                   # unit + integration
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test e2e      # live
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test ab       # A/B
QUARK_TEST_BROWSER=/path/to/chrome cargo test -p quark-launch --test session  # login survives restart
cargo bench -p quark-core
```

## Responsible use

Quark is a privacy and anti-detection research framework, in the spirit of
[Camoufox](https://github.com/daijro/camoufox) and BotBrowser. Use it **only** on systems, sites and accounts you are
authorised to operate, in line with the terms and laws that apply to you. Do not use it for fraud, unauthorised access,
or to harm others. See [`SECURITY.md`](SECURITY.md).

## Contributing

Contributions welcome — see [`CONTRIBUTING.md`](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md).
A new fingerprint surface must come with a consistency rule and a test.

## License

[MIT](LICENSE) © 2026 Hacı Mert Gökhan and the Quark Browser contributors.
